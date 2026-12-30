use super::*;
use crate::common::TestFolder;
use std::{
    fs,
    path::{Path, PathBuf},
};

const SHELL: &str = r#""C:\\WINDOWS\\System32\\WindowsPowerShell\\v1.0\\powershell.exe""#;

/// A copy with a file in it, next to something that is not its business.
fn copy() -> (TestFolder, PathBuf) {
    let place = TestFolder::new();
    let copy = place.join("copy");
    fs::create_dir_all(copy.join("src")).unwrap();
    fs::write(copy.join("src/cart.ts"), "").unwrap();
    fs::write(place.join("secret.txt"), "").unwrap();
    (place, copy)
}

fn reads(script: &str, from: &Path, copy: &Path) -> bool {
    is_plain_read(script, &Reach { folder: copy, given: &[], from }, true)
}

fn alone(line: &str, copy: &Path) -> bool {
    only_reads(line, &Reach { folder: copy, given: &[], from: copy }, true)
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
fn plain_readings_of_the_copy_do_not_wait() {
    let (_place, copy) = copy();
    for s in [
        "rg --files",
        "Get-ChildItem -Recurse -File | Select-Object -ExpandProperty FullName",
        r"Get-Content src\cart.ts; Get-Content src\cart.test.ts; Get-Content README.md",
        "get-content -Raw -LiteralPath 'src/cart.ts'",
        "Get-Content src/cart.ts -TotalCount 40",
        "Get-ChildItem -Path src -Filter *.ts -Recurse",
        "Select-String -Path src/*.ts -Pattern 'total(' -SimpleMatch",
        "rg -n -C 3 'total|sum' src",
        "rg -n -g '*.ts' -e total src",
        "git status --short",
        "git diff --stat; git log --oneline -n 5",
        "git show main src/cart.ts",
        "git diff; git show HEAD:src/cart.mjs; git log -1 --oneline",
        "Write-Output '--- cart'; Get-Content src/cart.ts",
        "Get-Content src/cart.ts | Select-String 'a' | Select-Object -First 5",
        "Get-Content 'src/envío.ts'",
    ] {
        assert!(reads(s, &copy, &copy), "{s}");
    }
    // Quoted: the folder of the tests can be a short name of Windows, as "RUNNER~1".
    let whole = format!("Get-Content '{}'", copy.join("src/cart.ts").display());
    assert!(reads(&whole, &copy, &copy));
    assert!(tokens(r"Get-Content C:\shop\src\cart.ts").is_some());
    assert!(reads("Get-Content ../README.md", &copy.join("src"), &copy));
    // An edit names its file as it is: there, a bracket is only a letter.
    assert!(is_inside(&copy, &copy, "app/[id]/page.tsx"));
}

#[test]
#[cfg(windows)]
fn whatever_could_do_something_else_waits() {
    let (_place, copy) = copy();
    for s in [
        "",
        "node --test",
        "Set-Content a.txt hi",
        "Remove-Item src",
        "Get-Content a.ts > b.ts",
        "Get-Content a.ts | Set-Content b.ts",
        "Get-Content a.ts | Out-File b.ts",
        "Get-Content a.ts; Remove-Item a.ts",
        "Get-Content a.ts\nRemove-Item a.ts",
        "Get-Content a.ts & Remove-Item a.ts",
        "Get-Content a.ts || Remove-Item a.ts",
        "Get-Content (Remove-Item a.ts)",
        "Get-Content $(Remove-Item a.ts)",
        "Get-Content \"$(Remove-Item a.ts)\"",
        "Get-Content $env:USERPROFILE",
        "Get-Content `\nx",
        "Get-ChildItem | ForEach-Object { Remove-Item $_ }",
        "Get-ChildItem | % Delete",
        "Get-ChildItem | Get-Content",
        "Get-Content a.ts -Wait",
        "Get-Content a.ts -OutVariable x",
        ". ./run.ps1",
        "./rg.exe --files",
        "'rg' --files",
        "rg --pre=run.bat x",
        "rg --pre run.bat x",
        "rg -z x",
        "rg 'a\\' ' --pre=run.bat x'",
        "rg 'a\"b' src",
        "rg \u{2018}a\u{2019} src",
        "rg x \u{2013}\u{2013}pre=run.bat",
        "rg -c -C",
        "git commit -m x",
        "git show HEAD:../../secret.txt",
        "git show c:/secret.txt",
        "Get-Content HEAD:src/cart.ts",
        "git diff --output=a.ts",
        "git diff --ext-diff",
        "git -c core.pager=run.bat log",
        "git branch new",
        "git checkout .",
        "git 'status'",
        "git diff '--output=a.ts'",
        "rg '--pre=run.bat' x",
        "Select-Object -First 1",
        "Get-Content '[s]rc/cart.ts'",
        "Select-String -Pattern KEY ../secret.txt",
        "Select-String ../secret.txt -Pattern KEY",
        "Get-ChildItem | Select-String -Pattern KEY ../secret.txt",
    ] {
        assert!(!reads(s, &copy, &copy), "{s:?}");
    }
}

#[test]
#[cfg(windows)]
fn what_is_not_of_the_copy_waits_too() {
    let (place, copy) = copy();
    for path in [
        "../secret.txt",
        r"src\..\..\secret.txt",
        r"C:\Users\ana\.ssh\id_rsa",
        "C:secret.txt",
        "/Windows/win.ini",
        r"\\server\share\a.txt",
        "//server/share/a.txt",
        "env:PATH",
        "cert:",
        "src/cart.ts:hidden",
        "~/.ssh/id_rsa",
        "~",
        r"/\server\share\a.txt",
        r"\/server/share/a.txt",
        "*/../../secret.txt",
        "../*",
    ] {
        assert!(!is_inside(&copy, &copy, path), "{path}");
        assert!(!reads(&format!("Get-Content '{path}'"), &copy, &copy), "{path}");
        // For git, what goes before a ":" is a commit, and it reads nothing else.
        let is_commit = path.find(':').is_some_and(|at| at > 1);
        let compared = format!("git diff '{path}' src");
        assert!(is_commit || !reads(&compared, &copy, &copy), "{compared}");
    }
    for from in [r"\\server\share", "//server/share"] {
        let before = std::time::Instant::now();
        assert!(!reads("rg --files", Path::new(from), &copy));
        assert!(before.elapsed().as_millis() < 100, "it went to look for {from}");
    }
    for s in ["Get-Content secret.txt", "rg --files", "Get-ChildItem"] {
        assert!(!reads(s, &place, &copy), "{s} from outside");
    }
    // A folder of the copy that is really another one.
    let mut link = std::process::Command::new("cmd");
    link.args(["/c", "mklink", "/J"]).args([&copy.join("link"), &*place]);
    let made = link.output().unwrap();
    assert!(made.status.success());
    assert!(!reads("Get-Content link/secret.txt", &copy, &copy));
}

#[test]
fn with_an_agent_its_skills_are_read_too_and_nothing_next_to_them() {
    let (place, copy) = copy();
    let crew = place.join("crew");
    let skills = crew.join("skills");
    fs::create_dir_all(skills.join("post")).unwrap();
    fs::create_dir_all(crew.join("hooks")).unwrap();
    fs::write(skills.join("post/SKILL.md"), "").unwrap();
    let of = |path: &str| crew.join(path).display().to_string();
    let reads_from = |from: &Path, skills: Option<PathBuf>, script: &str| {
        let given: Vec<_> = skills.iter().filter_map(|s| s.canonicalize().ok()).collect();
        is_plain_read(script, &Reach { folder: &copy, given: &given, from }, true)
    };
    let reads = |script: &str| reads_from(&copy, Some(skills.clone()), script);
    let (post, all) = (of("skills/post/SKILL.md"), of("skills"));
    for s in [
        format!("Get-Content -Raw -LiteralPath '{post}'"),
        format!("Get-Content '{post}'; Get-Content src/cart.ts"),
        format!("Get-ChildItem -Recurse '{all}'"),
        format!("rg --files '{all}'"),
        format!("Select-String -Path '{post}' -Pattern title"),
    ] {
        assert!(reads(&s), "{s}");
        assert!(!reads_from(&copy, None, &s), "a task without an agent: {s}");
    }
    for path in ["", "hooks", "instructions.md", "skills/../hooks", "skills.old/a.md", "skill*"] {
        assert!(!reads(&format!("Get-ChildItem '{}'", of(path))), "{path}");
    }
    for s in [
        format!("Set-Content '{post}' x"),
        format!("Get-Content '{post}' | Out-File a.md"),
        // It looks for a repository above, and what it runs there nobody saw.
        format!("git status '{all}'"),
        format!("git diff '{post}' src/cart.ts"),
        format!("git show 'HEAD:{post}'"),
    ] {
        assert!(!reads(&s), "{s}");
    }
    assert!(!reads_from(&skills, Some(skills.clone()), "rg --files"), "from outside its copy");
    assert!(!reads_from(&copy, Some(crew.join("gone")), &format!("rg --files '{all}'")));
}

#[test]
#[cfg(windows)]
fn skills_that_became_a_link_are_no_longer_those_it_was_given() {
    let (place, copy) = copy();
    let skills = place.join("crew/skills");
    fs::create_dir_all(&skills).unwrap();
    let given = [skills.canonicalize().unwrap()];
    let reach = Reach { folder: &copy, given: &given, from: &copy };
    let secret = format!("Get-Content '{}'", skills.join("secret.txt").display());
    assert!(is_plain_read(&secret, &reach, true), "a file that is not there yet");
    fs::remove_dir(&skills).unwrap();
    let link = skills.display().to_string().replace('/', "\\");
    let mut make = std::process::Command::new("cmd");
    make.args(["/c", "mklink", "/J", &link]).arg(&*place);
    assert!(make.output().unwrap().status.success());
    assert!(!is_plain_read(&secret, &reach, true), "it reads whatever the link leads to");
    fs::remove_dir(&skills).unwrap();
}

#[test]
#[cfg(windows)]
fn a_reading_is_told_by_its_files_also_when_its_copy_is_gone() {
    let told = |script: &str| {
        looked_at(&format!("{SHELL} -Command \"{script}\""), r"C:\gone\src", r"C:\gone", r"C:\crew")
    };
    let read = |name: &str| (Verb::Read, name.to_owned());
    let searched = |text: &str| (Verb::Search, text.to_owned());
    for (script, expected) in [
        (r"Get-Content cart.ts; gc ..\README.md", vec![read("src/cart.ts"), read("README.md")]),
        (r"Get-Content -Raw 'c:\Gone\src\cart.ts'", vec![read("src/cart.ts")]),
        ("cat a.ts, b.ts | Select-Object -First 5", vec![read("src/a.ts"), read("src/b.ts")]),
        ("Write-Output '--- cart'; Get-Content cart.ts", vec![read("src/cart.ts")]),
        ("Get-Content app/[id].ts", vec![]),
        (r"Get-Content C:\crew\skills\post\SKILL.md", vec![read("skills/post/SKILL.md")]),
        (r"Get-Content C:\crew\hooks\hooks.json", vec![]),
        ("Get-Content *.ts", vec![searched("Get-Content *.ts")]),
        ("rg -n 'total|sum' .", vec![searched("rg -n 'total|sum' .")]),
        (
            "gci -File | sort Name; Get-Content cart.ts",
            vec![searched("gci -File | sort Name"), read("src/cart.ts")],
        ),
        // What it says is a command, or is not of its copy, is shown as it came.
        ("git status --short; Get-Content cart.ts", vec![]),
        ("Get-Content cart.ts | Set-Content b.ts", vec![]),
        ("Get-Content ../../secret.txt", vec![]),
        ("Get-Content C:/Users/ana/.ssh/id_rsa", vec![]),
        ("Get-Content ~/.ssh/id_rsa", vec![]),
        ("Get-Location", vec![]),
        ("Get-Location; Get-Content cart.ts", vec![]),
        ("node --test", vec![]),
    ] {
        assert_eq!(told(script), expected, "{script}");
    }
    assert_eq!(looked_at("./powershell.exe -Command 'rg x'", r"C:\gone", r"C:\gone", ""), []);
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
