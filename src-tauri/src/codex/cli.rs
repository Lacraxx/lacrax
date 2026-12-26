//! Finds the Codex installed on this machine, and leaves a turn of it running.

use super::bridge::Job;
use crate::{
    ai::{self, Launch},
    common::{Program, Reason, Res, drop_variables, find, no_window},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const PROGRAM: Program = Program {
    missing: Reason::CodexMissing,
    moved: Reason::CodexMoved,
    not_opened: Reason::CodexNotOpened,
    silent: Reason::CodexSilent,
    version_at: 1,
};
const NAMES: &[&str] = if cfg!(windows) { &["codex.exe", "codex.cmd"] } else { &["codex"] };

pub fn locate(chosen: &str) -> Res<PathBuf> {
    let own = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs/OpenAI/Codex/bin"))
    } else {
        std::env::home_dir().map(|h| h.join(".local/bin"))
    };
    PROGRAM.locate(chosen, || find(NAMES, own).or_else(of_its_app))
}

/// The one inside the Codex app of the Microsoft Store, whose folder changes with each version.
#[cfg(windows)]
fn of_its_app() -> Option<PathBuf> {
    use windows::{
        Win32::Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
        core::{HSTRING, PWSTR},
    };
    let family = HSTRING::from("OpenAI.Codex_2p2nqsd0c76g0");
    let (mut count, mut length) = (0, 0);
    // SAFETY: asked twice, as every list of Windows. With no room given, this one only counts.
    let _ = unsafe { GetPackagesByPackageFamily(&family, &mut count, None, &mut length, None) };
    let (mut names, mut text) = (vec![PWSTR::null(); count as usize], vec![0u16; length as usize]);
    let (all, letters) = (Some(names.as_mut_ptr()), Some(PWSTR(text.as_mut_ptr())));
    // SAFETY: both lists have the room that it asked for, and outlive the call.
    let found =
        unsafe { GetPackagesByPackageFamily(&family, &mut count, all, &mut length, letters) };
    found.ok().ok()?;
    names.iter().rev().find_map(|name| {
        let mut length = 1024;
        let mut path = vec![0u16; length as usize];
        let there = Some(PWSTR(path.as_mut_ptr()));
        // SAFETY: the name is inside `text`, still alive, and `path` has the length that is told.
        let known =
            unsafe { GetPackagePathByFullName(windows::core::PCWSTR(name.0), &mut length, there) };
        known.ok().ok()?;
        let folder = String::from_utf16_lossy(&path[..(length as usize).checked_sub(1)?]);
        Some(PathBuf::from(folder).join("app/resources/codex.exe")).filter(|p| p.is_file())
    })
}

#[cfg(not(windows))]
fn of_its_app() -> Option<PathBuf> {
    None
}

pub(super) fn command(codex: &Path) -> Command {
    let mut c = Command::new(codex);
    no_window(&mut c);
    drop_variables(&mut c, |n| n.starts_with("CODEX_") && n != "CODEX_HOME");
    c
}

pub fn version(codex: &Path) -> Res<String> {
    PROGRAM.version(&mut command(codex))
}

pub fn sign_in(codex: &Path) -> Res<()> {
    PROGRAM.sign_in(command(codex).arg("login"))
}

/// How an agent is told what it knows to do: here a skill is a file to open.
pub fn about_skills(_plugin: &str, own: &[&str], place: &str) -> String {
    let files: Vec<_> = own.iter().map(|skill| format!("{place}/{skill}/SKILL.md")).collect();
    format!(
        " Your own skills are {}: when one fits what is asked, open it whole before you begin, \
         with its whole path and on its own. A document that a skill names, or that is named \
         below without saying where, is in the folder of that skill and not in the project.",
        files.join(", ")
    )
}

/// Codex leaves as soon as nobody listens to it: `helper`, a copy of Lacrax, stays with it.
pub fn launch(codex: &Path, helper: &Path, l: &Launch) -> Res<(u32, u64)> {
    let failed = |e: std::io::Error| Reason::TaskNotPrepared.with(e);
    fs::create_dir_all(l.run.permissions()).map_err(failed)?;
    Job::of(codex, l).leave(l.run).map_err(failed)?;
    let mut c = Command::new(helper);
    no_window(&mut c).arg("codex").arg(l.run.folder()).current_dir(l.folder);
    ai::write_to_files(&mut c, l.run).map_err(failed)?;
    ai::open(&mut c).map_err(failed)
}
