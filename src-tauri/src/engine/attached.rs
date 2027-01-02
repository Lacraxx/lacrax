//! What the person gives with a message: images, files, and folders to read.

use super::{Engine, ImageAttachment, Said, review, said};
use crate::{
    ai::{AiKind, Attached},
    common::{Reason, Res, now, unreadable},
    db::{Task, Turn},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use uuid::Uuid;

/// What an AI can look at, and how each kind is kept.
const IMAGES: [(&str, &str); 4] =
    [("image/png", "png"), ("image/jpeg", "jpg"), ("image/gif", "gif"), ("image/webp", "webp")];

const MOST_OF_AN_IMAGE: u64 = 10 * 1024 * 1024;
const MOST_OF_A_FILE: u64 = 100 * 1024 * 1024;

/// Nobody asked for this turn, and what it says takes the place of the answer before it.
const AS_BEFORE: &str = "[Then end with the answer that you gave before, brought up to date, and with its last line. The person \
reads only that one, and knows nothing of this.]";
const AND_NOW: &str = "[Do that first, and then what the person asks for now:]\n\n";

/// What the person chose or dropped, told apart: an image is seen, and the rest is named.
#[derive(Serialize, Default)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Looked {
    pub images: Vec<ImageAttachment>,
    pub attached: Vec<Attached>,
}

fn mime_of(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let ext = if ext == "jpeg" { "jpg" } else { &ext };
    IMAGES.iter().find(|(_, known)| *known == ext).map(|(mime, _)| *mime)
}

pub fn look_at(paths: &[PathBuf]) -> Res<Looked> {
    let mut all = Looked::default();
    for path in paths {
        let about = fs::metadata(path).map_err(unreadable(path))?;
        let one = one_of(path, about.is_dir());
        if about.is_file() && about.len() > MOST_OF_A_FILE {
            return Err(Reason::AttachedTooBig.with(one.name));
        }
        match mime_of(path).filter(|_| about.is_file() && about.len() <= MOST_OF_AN_IMAGE) {
            Some(mime) => {
                let data = BASE64_STANDARD.encode(fs::read(path).map_err(unreadable(path))?);
                all.images.push(ImageAttachment { mime: mime.into(), data });
            }
            None => all.attached.push(one),
        }
    }
    Ok(all)
}

fn one_of(path: &Path, is_folder: bool) -> Attached {
    // The root of a disk has no name.
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    Attached { name, path: path.to_string_lossy().into_owned(), is_folder }
}

/// Two with the same name, from two folders, do not take each other's place.
fn free_name(dir: &Path, name: &str) -> String {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|n| if n == 1 { name.to_owned() } else { format!("{stem}-{n}{ext}") })
        .find(|name| !dir.join(name).exists())
        .unwrap_or_default()
}

/// Each file as it is now, in `dir`. A folder stays where it is.
pub(super) fn keep_files(dir: &Path, given: &[Attached]) -> Res<Vec<Attached>> {
    let keep = |given: &Attached| {
        let path = Path::new(&given.path);
        let one = one_of(path, fs::metadata(path).map_err(unreadable(path))?.is_dir());
        if one.is_folder {
            return Ok(one);
        }
        fs::create_dir_all(dir).map_err(|e| Reason::PromptNotSaved.with(e))?;
        let name = free_name(dir, &one.name);
        let copy = dir.join(&name);
        fs::copy(path, &copy).map_err(unreadable(path))?;
        Ok(Attached { name, path: copy.to_string_lossy().into_owned(), is_folder: false })
    };
    given.iter().map(keep).collect()
}

impl Engine {
    /// Writes to disk what its AI will receive. A file goes as it is now, and a folder stays put.
    pub(super) fn prepare_turn(&self, t: &Task, said: &Said) -> Res<Turn> {
        let Said { text, images, attached: given, comments, .. } = said;
        let about = review::tell(t, comments)?;
        let id = Uuid::new_v4().to_string();
        let run = self.run(&id);
        let failed = |e: io::Error| Reason::PromptNotSaved.with(e);
        fs::create_dir_all(run.folder()).map_err(failed)?;
        let mut full = format!("{text}\n\n{about}").trim().to_owned();
        if let Some(clash) = self.told_of_clash(t)? {
            let then = if full.is_empty() { AS_BEFORE } else { AND_NOW };
            full = format!("{clash}\n\n{then}{full}");
        }
        let mut tell = |what: &str, paths: &[PathBuf]| {
            if !paths.is_empty() {
                full.push_str(&format!("\n\n{what}:"));
                paths.iter().for_each(|p| full.push_str(&format!("\n- {}", p.display())));
            }
        };
        let seen = keep_images(&run.attachments(), images)?;
        // Codex gets them with the message, and Claude has to open them.
        if t.ai.kind == AiKind::Claude {
            tell("Attached images (open them to see them)", &seen);
        }
        let kept = keep_files(&run.files(), given)?;
        let of = |is_folder: bool| -> Vec<PathBuf> {
            kept.iter().filter(|x| x.is_folder == is_folder).map(|x| (&x.path).into()).collect()
        };
        tell("Attached files (open them to see them)", &of(false));
        tell(
            "Attached folders (read what you need there with your file tools: a command that names one of them stops until the \
person allows it. Change nothing in them unless asked)",
            &of(true),
        );
        // In the history, where each one was.
        let was =
            |(one, given): (Attached, &Attached)| Attached { path: given.path.clone(), ..one };
        let attached = kept.into_iter().zip(given).map(was).collect();
        fs::write(run.instruction(), full).map_err(failed)?;
        Ok(Turn {
            id,
            ai: t.ai,
            model: t.model.clone(),
            effort: t.effort.clone(),
            instruction: text.clone(),
            images: images.len() as u32,
            attached,
            comments: comments.clone(),
            asked_at: now(),
            ..Default::default()
        })
    }

    /// Those of a turn, as they were kept for its AI. One that is gone is not worth stopping for.
    pub(super) fn images_of(&self, turn: &Turn) -> Vec<ImageAttachment> {
        read_images(&self.run(&turn.id).attachments(), turn.images)
    }

    /// Those of a message, for the person to see them again. `waiting`: nobody has read it yet.
    pub fn pictures(&self, turn: &str, waiting: Option<&str>) -> Vec<ImageAttachment> {
        // It becomes part of a path.
        if Uuid::parse_str(turn).is_err() {
            return Vec::new();
        }
        let run = self.run(turn);
        match waiting {
            Some(id) => said::images_waiting(&run, id),
            None => read_images(&run.attachments(), run.images().len() as u32),
        }
    }

    /// The same with the rest: a file comes from the copy that was made of it.
    pub(super) fn attached_of(&self, turn: &Turn) -> Vec<Attached> {
        let files = self.run(&turn.id).files();
        let path = |x: &Attached| {
            if x.is_folder { PathBuf::from(&x.path) } else { files.join(&x.name) }
        };
        let is_there = |x: &Attached| path(x).exists();
        turn.attached
            .iter()
            .filter(|x| is_there(x))
            .map(|x| Attached { path: path(x).to_string_lossy().into_owned(), ..x.clone() })
            .collect()
    }

    /// All that was given to a task, from its first message: its agent can go back to it.
    pub(super) fn given_to(&self, task: &str) -> Res<Vec<PathBuf>> {
        let turns = self.db().turns(task)?;
        let of_a_turn = |turn: &Turn| {
            let run = self.run(&turn.id);
            let folders = turn.attached.iter().filter(|x| x.is_folder).map(|x| (&x.path).into());
            let kept = [run.attachments(), run.files()].into_iter();
            kept.chain(folders).filter(|p: &PathBuf| p.is_dir()).collect::<Vec<_>>()
        };
        Ok(turns.iter().flat_map(of_a_turn).collect())
    }
}

/// Those that `keep_images` left there.
pub(super) fn read_images(dir: &Path, how_many: u32) -> Vec<ImageAttachment> {
    let read = |n: u32| {
        IMAGES.iter().find_map(|(mime, ext)| {
            let data = fs::read(dir.join(format!("{n}.{ext}"))).ok()?;
            Some(ImageAttachment { mime: (*mime).into(), data: BASE64_STANDARD.encode(data) })
        })
    };
    (1..=how_many).filter_map(read).collect()
}

pub(super) fn keep_images(dir: &Path, images: &[ImageAttachment]) -> Res<Vec<PathBuf>> {
    let failed = |e: io::Error| Reason::PromptNotSaved.with(e);
    if !images.is_empty() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    let keep = |(i, image): (usize, &ImageAttachment)| {
        let known = IMAGES.iter().find(|(mime, _)| *mime == image.mime);
        let (_, ext) = known.ok_or(Reason::ImageType)?;
        let path = dir.join(format!("{}.{ext}", i + 1));
        let data = BASE64_STANDARD.decode(&image.data).map_err(|_| Reason::ImageDamaged)?;
        fs::write(&path, data).map_err(failed)?;
        Ok(path)
    };
    images.iter().enumerate().map(keep).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn what_is_chosen_is_told_apart() {
        let place = TestFolder::new();
        fs::create_dir(place.join("brand")).unwrap();
        for name in ["photo.JPEG", "invoice.pdf", ".env"] {
            fs::write(place.join(name), "x").unwrap();
        }
        let paths = ["photo.JPEG", "invoice.pdf", "brand", ".env"].map(|name| place.join(name));
        let all = look_at(&paths).unwrap();
        assert_eq!((all.images.len(), all.images[0].mime.as_str()), (1, "image/jpeg"));
        let told: Vec<_> = all.attached.iter().map(|x| (x.name.as_str(), x.is_folder)).collect();
        assert_eq!(told, [("invoice.pdf", false), ("brand", true), (".env", false)]);
        let gone = look_at(&[place.join("gone.pdf")]).err().unwrap();
        assert_eq!(gone.reason, Reason::FileUnreadable);
    }

    #[test]
    fn two_files_with_one_name_are_two() {
        let place = TestFolder::new();
        for (name, next) in [("a.tar.gz", "a.tar-2.gz"), ("notes", "notes-2"), (".env", ".env-2")] {
            assert_eq!(free_name(&place, name), name);
            fs::write(place.join(name), "").unwrap();
            assert_eq!(free_name(&place, name), next);
        }
    }
}
