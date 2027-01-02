//! Finds the Codex installed on this machine, and says how an agent uses its skills with it.

use crate::{
    ai::Profile,
    common::{Program, Reason, Res, drop_variables, find, no_window, winget},
};
use std::{
    path::PathBuf,
    process::{Child, Command},
};

const PROGRAM: Program = Program {
    missing: Reason::CodexMissing,
    moved: Reason::CodexMoved,
    not_opened: Reason::CodexNotOpened,
    silent: Reason::CodexSilent,
    version_at: 1,
};
/// How winget calls it.
pub(crate) const PACKAGE: &str = "OpenAI.Codex";
/// The last two are how an old winget leaves it where it cannot make a link.
const NAMES: &[&str] = if cfg!(windows) {
    &[
        "codex.exe",
        "codex.cmd",
        "codex-x86_64-pc-windows-msvc.exe",
        "codex-aarch64-pc-windows-msvc.exe",
    ]
} else {
    &["codex"]
};

pub fn locate(chosen: &str) -> Res<PathBuf> {
    PROGRAM.locate(chosen, || {
        let own = if cfg!(windows) {
            let data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            data.map(|d| d.join("Programs/OpenAI/Codex/bin"))
        } else {
            std::env::home_dir().map(|h| h.join(".local/bin"))
        };
        find(NAMES, own.into_iter().chain(winget::places(PACKAGE))).or_else(of_its_app)
    })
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

/// Its other variables are of a session, or a key of the first account that would win over any.
pub(super) fn command(codex: &Profile) -> Command {
    let mut c = Command::new(&codex.path);
    no_window(&mut c);
    drop_variables(&mut c, |n| n.starts_with("CODEX_") && n != "CODEX_HOME");
    if let Some(home) = &codex.home {
        c.env("CODEX_HOME", home);
    }
    c
}

pub fn version(codex: &Profile) -> Res<String> {
    PROGRAM.version(&mut command(codex))
}

pub fn sign_in(codex: &Profile) -> Res<Option<Child>> {
    PROGRAM.sign_in(command(codex).arg("login"))
}

/// What it has of that account on this computer, wherever it keeps it. It is asked to forget it.
pub fn sign_out(codex: &Profile) -> Res<()> {
    PROGRAM.ask(command(codex).arg("logout"), Reason::CodexError)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_account_is_opened_in_its_folder() {
        let home = |home: Option<&str>| {
            let c = command(&Profile { path: "codex".into(), home: home.map(Into::into) });
            let own = c.get_envs().find(|(name, _)| *name == "CODEX_HOME");
            own.and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
        };
        assert_eq!(home(Some("accounts/codex-2")).as_deref(), Some("accounts/codex-2"));
        assert_eq!(home(None), None, "the first one is as the person has it");
    }
}
