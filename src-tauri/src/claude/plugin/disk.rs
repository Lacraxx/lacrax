//! The folder of an agent: read whole or not at all, and changed at once.

use super::{
    Files, INSTRUCTIONS, LONGEST, MANIFEST, MOST_FILES,
    check::{check_manifest, has_a_place},
    invalid, name_of,
};
use crate::common::{Reason, Res};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Everything in a folder or nothing: Claude Code would also load what has no place here.
pub fn load(folder: &Path) -> Res<Files> {
    let mut files = Files::new();
    walk(folder, "", &mut files)?;
    Ok(files)
}

fn walk(folder: &Path, above: &str, files: &mut Files) -> Res<()> {
    let unreadable =
        |e: std::io::Error| Reason::FileUnreadable.with(format!("{}: {e}", folder.display()));
    for entry in fs::read_dir(folder).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let (kind, name) = (
            entry.file_type().map_err(unreadable)?,
            entry.file_name().to_string_lossy().into_owned(),
        );
        let path = format!("{above}{name}");
        // A link could change what it leads to after it was read.
        if kind.is_symlink() || files.len() > MOST_FILES {
            return Err(invalid(&path));
        }
        let is_top = above.is_empty();
        if kind.is_dir() {
            // What git or an editor leave next to it, that Claude Code does not look at.
            if is_top && name.starts_with('.') && name != ".claude-plugin" {
                continue;
            }
            walk(&entry.path(), &format!("{path}/"), files)?;
            continue;
        }
        let is_note = name.ends_with(".md") || name.ends_with(".txt") || name == "LICENSE";
        if is_top && (name.starts_with(".git") || is_note) && path != INSTRUCTIONS {
            continue;
        }
        // Before it is read: the person can choose any folder, with anything in it.
        let is_long = entry.metadata().map_err(unreadable)?.len() > LONGEST as u64;
        if is_long || (path != MANIFEST && !has_a_place(&path)) {
            return Err(invalid(&path));
        }
        let bytes = fs::read(entry.path()).map_err(unreadable)?;
        let text = String::from_utf8(bytes).map_err(|_| invalid(&path))?.replace("\r\n", "\n");
        if path == MANIFEST {
            check_manifest(&text)?;
        } else {
            files.insert(path, text);
        }
    }
    Ok(())
}

/// What a plugin says of itself: its name, and what it is for.
pub fn manifest(folder: &Path) -> (String, String) {
    let text = fs::read_to_string(folder.join(MANIFEST)).unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or_default();
    let of = |key: &str| v[key].as_str().unwrap_or_default().trim().to_owned();
    let shown = of("displayName");
    (if shown.is_empty() { of("name") } else { shown }, of("description"))
}

/// The new one while it is written, and the one of before while they change places.
fn aside(folder: &Path) -> (PathBuf, PathBuf) {
    (folder.with_extension("new"), folder.with_extension("old"))
}

/// Lacrax closed while they changed places: the one of before is still whole.
pub fn recover(folder: &Path) {
    let (_, old) = aside(folder);
    if !folder.exists() && old.exists() {
        let _ = fs::rename(old, folder);
    }
}

/// Whole, or as it was before. `name` goes before its skills: "mara:blog-post".
pub fn save(folder: &Path, files: &Files, name: &str, about: &str) -> Res<()> {
    let failed =
        |e: std::io::Error| Reason::FileNotSaved.with(format!("{}: {e}", folder.display()));
    recover(folder);
    let (new, old) = aside(folder);
    for left in [&new, &old] {
        if left.exists() {
            fs::remove_dir_all(left).map_err(failed)?;
        }
    }
    let manifest =
        json!({"name": name_of(name), "description": about, "version": "1.0.0"}).to_string();
    for (path, text) in files.iter().chain([(&MANIFEST.to_owned(), &manifest)]) {
        let file = new.join(path);
        fs::create_dir_all(file.parent().unwrap_or(&new)).map_err(failed)?;
        fs::write(&file, text).map_err(failed)?;
        // Its hooks open them, and out of Windows a file that is only written cannot be run.
        #[cfg(unix)]
        if path.starts_with("hooks/") || path.starts_with("scripts/") {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).map_err(failed)?;
        }
    }
    // With something of it open, Windows refuses here, and nothing has changed.
    if folder.exists() {
        fs::rename(folder, &old).map_err(failed)?;
    }
    if let Err(e) = fs::rename(&new, folder) {
        recover(folder);
        return Err(failed(e));
    }
    let _ = fs::remove_dir_all(old);
    Ok(())
}
