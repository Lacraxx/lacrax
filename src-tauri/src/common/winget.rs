//! winget, the installer that comes with Windows: it brings a program for this person alone.

use super::{Reason, Res, find, no_window, plain_text, truncate_text};
use std::{
    env, fs, iter,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// It calls it a failure that there is nothing newer to bring.
const NOTHING_NEWER: i32 = 0x8A15_002B_u32 as i32;

/// What the person would write in a terminal to have it.
pub(crate) fn line(package: &str) -> String {
    format!("winget install {package}")
}

/// Nothing: this PC does not have it, as any that is not Windows.
pub(crate) fn locate() -> Option<PathBuf> {
    let own = local_data().map(|d| d.join("Microsoft/WindowsApps"));
    find(&["winget.exe"], own).filter(|_| cfg!(windows))
}

/// Where it leaves a program. Only what opens after that has the folder in its PATH.
pub(crate) fn places(package: &str) -> Vec<PathBuf> {
    local_data().map_or_else(Vec::new, |d| places_in(&d.join("Microsoft/WinGet"), package))
}

fn local_data() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

/// Its links, which not every Windows allows, and "OpenAI.Codex_Microsoft.Winget.Source_8we…".
fn places_in(own: &Path, package: &str) -> Vec<PathBuf> {
    let is_its = |name: &str| name.strip_prefix(package).is_some_and(|rest| rest.starts_with('_'));
    let folders = fs::read_dir(own.join("Packages")).into_iter().flatten().flatten();
    let its = folders.filter(|d| is_its(&d.file_name().to_string_lossy())).map(|d| d.path());
    iter::once(own.join("Links")).chain(its).collect()
}

/// It put this program here, and so nobody else brings it a newer version.
pub(crate) fn brought(program: &Path) -> bool {
    let folders: Vec<_> = program.iter().collect();
    folders.windows(2).any(|w| w[0] == "Microsoft" && w[1] == "WinGet")
}

/// Brings it, or a newer one. `opened` is told its pid, for whoever wants to stop it.
pub(crate) fn run(
    winget: &Path,
    action: &str,
    package: &str,
    more: &[&str],
    opened: impl FnOnce(u32),
) -> Res<()> {
    let mut c = Command::new(winget);
    c.args([action, "--id", package, "--exact", "--source", "winget", "--silent"])
        .args(more)
        // The person reads it before pressing, and here there is nobody to ask.
        .args(["--accept-package-agreements", "--accept-source-agreements"])
        .arg("--disable-interactivity")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = no_window(&mut c).spawn().map_err(|e| Reason::NotInstalled.with(e))?;
    opened(child.id());
    let done = child.wait_with_output().map_err(|e| Reason::NotInstalled.with(e))?;
    if done.status.success() || done.status.code() == Some(NOTHING_NEWER) {
        return Ok(());
    }
    let said = plain_text(&String::from_utf8_lossy(&done.stdout));
    // It ends with why, in the language of Windows.
    let why = said.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or_default();
    Err(Reason::NotInstalled.with(truncate_text(why, 400)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    #[test]
    fn a_program_is_looked_for_in_its_own_folder_and_in_no_other() {
        let own = TestFolder::new();
        let folder = |name: &str| own.join("Packages").join(name);
        let codex = folder("OpenAI.Codex_Microsoft.Winget.Source_8wekyb3d8bbwe");
        for f in [&codex, &folder("OpenAI.CodexOther_Microsoft"), &folder("OpenAI.Codex")] {
            fs::create_dir_all(f).unwrap();
        }
        assert_eq!(places_in(&own, "OpenAI.Codex"), [own.join("Links"), codex]);
        assert_eq!(places_in(&own.join("none"), "OpenAI.Codex"), [own.join("none/Links")]);
    }

    #[test]
    fn what_it_brought_is_known_by_its_place() {
        let at = |path: &str| brought(&path.split('/').collect::<PathBuf>());
        assert!(at("C:/Users/ana/AppData/Local/Microsoft/WinGet/Links/claude.exe"));
        assert!(at("C:/Users/ana/AppData/Local/Microsoft/WinGet/Packages/a_b/claude.exe"));
        assert!(!at("C:/Users/ana/.local/bin/claude.exe"));
        assert!(!at("C:/WinGet/claude.exe"));
    }

    #[cfg(windows)]
    #[test]
    fn it_brings_one_or_says_why_it_could_not() {
        let folder = TestFolder::new();
        let winget = folder.join("winget.cmd");
        let mut pid = 0;
        fs::write(&winget, "@echo %* > \"%~dp0asked\"").unwrap();
        assert_eq!(
            run(&winget, "install", "OpenAI.Codex", &["--scope", "user"], |id| pid = id),
            Ok(())
        );
        let asked = fs::read_to_string(folder.join("asked")).unwrap();
        assert!(asked.starts_with("install --id OpenAI.Codex --exact --source winget"), "{asked}");
        assert!(asked.contains("--disable-interactivity"), "there is nobody to answer it");
        assert!(asked.contains(" --scope user "), "{asked}");
        assert_ne!(pid, 0);
        fs::write(&winget, "@echo Found it\r\n@echo No connection\r\n@echo.\r\n@exit /b 1")
            .unwrap();
        let no = run(&winget, "install", "OpenAI.Codex", &[], drop);
        assert_eq!(no, Err(Reason::NotInstalled.with("No connection")));
        fs::write(&winget, "@exit /b -1978335189").unwrap();
        assert_eq!(run(&winget, "upgrade", "OpenAI.Codex", &[], drop), Ok(()), "nothing newer");
        let gone = run(&folder.join("gone.exe"), "install", "OpenAI.Codex", &[], drop).unwrap_err();
        assert_eq!(gone.reason, Reason::NotInstalled);
    }
}
