use super::*;
use crate::common::TestFolder;
use std::{
    fs,
    path::{Path, PathBuf},
};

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
    only_looks(script, &Reach { folder: copy, given: &[], from }, true)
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
fn what_the_computer_says_of_itself_does_not_wait() {
    let (_place, copy) = copy();
    for s in [
        // As Claude asked for the hour, and the person had to say yes.
        r#"Get-Date -Format "yyyy-MM-dd HH:mm:ss zzz"; (Get-TimeZone).DisplayName"#,
        "Get-Date",
        "(Get-Date).DayOfWeek",
        "Get-Process | Select-Object -First 3",
        "Get-Process -Name node | Sort-Object CPU -Descending | Select-Object -First 5",
        "(Get-Process | Select-Object -First 1).Name",
        "$PSVersionTable",
        "$PSVersionTable.PSVersion",
        "($PSVersionTable).PSVersion.Major",
        "node --version",
        "node --version; node -v; git --version; python --version",
        "(Get-Content src/cart.ts).Length",
        "(Get-ChildItem src | Select-String total).Count",
    ] {
        assert!(reads(s, &copy, &copy), "{s}");
        assert!(says_it_looks(s), "{s}");
    }
    // Told by its words, it does not matter where it looked: nobody is letting it through.
    assert!(says_it_looks("Get-Content C:/other/a.txt") && !says_it_looks("npm test"));
}

#[test]
fn what_only_looks_like_it_waits() {
    let (_place, copy) = copy();
    for s in [
        // With nothing behind them they run what comes next, or a program of the project.
        "node",
        "python",
        "python -v",
        "node --version x.js",
        "node x.js --version",
        "node '--version'",
        "./node --version",
        "./node.exe --version",
        // Its ".npmrc" can say where the npm to run is, and that one was run (npm 11, Windows).
        "npm --version",
        "npm -v",
        "yarn --version",
        "pnpm --version",
        "cargo --version",
        "dotnet --version",
        "npx tool --version",
        "npm --version --prefix x",
        "Get-Content a.ts | node --version",
        "Set-Date 2020-01-01",
        "Get-Date -Date (Remove-Item a.ts)",
        "Get-Process -ComputerName other",
        "Get-Process node | Stop-Process",
        "(Get-Process node).Kill()",
        "(Get-Date).AddDays(1)",
        "(Get-Date",
        "(Get-Date; Remove-Item a.ts)",
        "(Get-Date)x",
        "(Get-Date)..x",
        "((Get-Date))",
        "(Remove-Item a.ts).Name",
        "Get-Date)",
        "$PSVersionTable.Clear()",
        "$PSVersionTable = 1",
        "$PSVersionTables",
        "Get-Content $PSVersionTable.PSEdition",
        "Get-Content a.ts | Select-String $PSVersionTable",
        "$PSVersion",
        "$env:USERPROFILE",
        "($env:KEY)",
        "$(Get-Date)",
        "(Get-Content ../secret.txt).Length",
    ] {
        assert!(!reads(s, &copy, &copy), "{s:?}");
    }
    // Alone nobody saw what it left in the folder, and git could run it. Its version is not that.
    let alone = |s| only_looks(s, &Reach { folder: &copy, given: &[], from: &copy }, false);
    assert!(!alone("git status") && alone("git --version") && alone("Get-Date"));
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
        only_looks(script, &Reach { folder: &copy, given: &given, from }, true)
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
    assert!(only_looks(&secret, &reach, true), "a file that is not there yet");
    fs::remove_dir(&skills).unwrap();
    let link = skills.display().to_string().replace('/', "\\");
    let mut make = std::process::Command::new("cmd");
    make.args(["/c", "mklink", "/J", &link]).arg(&*place);
    assert!(make.output().unwrap().status.success());
    assert!(!only_looks(&secret, &reach, true), "it reads whatever the link leads to");
    fs::remove_dir(&skills).unwrap();
}

#[test]
fn a_reading_is_told_by_its_files_also_when_its_copy_is_gone() {
    let told = |script: &str| looked_at(script, r"C:\gone\src", r"C:\gone", r"C:\crew");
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
        // Of the computer, and not of its files.
        ("Get-Date; Get-Content cart.ts", vec![]),
    ] {
        assert_eq!(told(script), expected, "{script}");
    }
}
