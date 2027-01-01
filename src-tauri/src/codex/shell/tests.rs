use super::*;
use crate::common::TestFolder;
use std::{
    fs,
    path::{Path, PathBuf},
};

const SHELL: &str = r#""C:\\WINDOWS\\System32\\WindowsPowerShell\\v1.0\\powershell.exe""#;

fn copy() -> (TestFolder, PathBuf) {
    let place = TestFolder::new();
    let copy = place.join("copy");
    fs::create_dir_all(&copy).unwrap();
    (place, copy)
}

fn alone(line: &str, copy: &Path) -> bool {
    only_looks(line, &Reach { folder: copy, given: &[], from: copy }, true)
}

#[test]
#[cfg(unix)]
fn out_of_windows_its_shell_is_one_more_file_and_is_shown_as_it_is() {
    let (_place, copy) = copy();
    let shell = "C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe";
    for shell in [shell, SHELL, "/bin/bash"] {
        let line = format!("{shell} -Command 'rg --files'");
        assert_eq!(script(&line), None, "{shell}");
        assert!(!alone(&line, &copy), "{shell}");
    }
}

#[test]
#[cfg(windows)]
fn the_person_reads_what_runs_and_not_the_shell() {
    let of = |rest: &str| script(&format!("{SHELL} {rest}"));
    assert_eq!(of("-Command 'rg --files'").unwrap(), "rg --files");
    let quoted = r#"-Command "git commit -m \"Add note\"; Get-Content src\\a.ts""#;
    assert_eq!(of(quoted).unwrap(), r#"git commit -m "Add note"; Get-Content src\a.ts"#);
    assert_eq!(of("-NoProfile -Command 'node --test'").unwrap(), "node --test");
    // Anything else is shown whole, as it came.
    for odd in ["-EncodedCommand abc", "-Command a b", "-File x.ps1", "-Command 'open"] {
        assert_eq!(of(odd), None, "{odd}");
    }
    assert_eq!(script("cmd.exe /c dir"), None);
    // One that is not of Windows is shown: it can be anything with that name.
    for own in [
        "C:/copy/powershell.exe",
        "powershell.exe",
        "C:/Windows/../copy/pwsh.exe",
        "'C:/Program Files/PowerShell/../../copy/pwsh.exe'",
    ] {
        assert_eq!(script(&format!("{own} -Command 'npm test'")), None, "{own}");
    }
}

#[test]
fn a_shell_that_comes_from_the_copy_is_not_trusted() {
    let (_place, copy) = copy();
    let of_the_system = format!("{SHELL} -Command 'rg --files'");
    assert_eq!(alone(&of_the_system, &copy), cfg!(windows));
    // With the system inside of the copy, its shell is one more file that the agent can change.
    assert!(!alone(&of_the_system, Path::new("C:/Windows")));
    let own = copy.join("powershell.exe").display().to_string().replace('\\', "/");
    assert!(!alone(&format!("{own} -Command 'rg --files'"), &copy));
    assert!(!alone("powershell.exe -Command 'rg --files'", &copy));
}

#[test]
fn a_reading_from_any_other_shell_is_told_as_the_command_that_it_is() {
    let of = |line: &str| looked_at(line, r"C:\gone", r"C:\gone", "");
    assert_eq!(of("./powershell.exe -Command 'rg x'"), []);
    let known = of(&format!("{SHELL} -Command 'rg x'"));
    assert_eq!(known.len(), usize::from(cfg!(windows)));
}
