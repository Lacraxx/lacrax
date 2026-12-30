use super::*;
use crate::{
    common::TestFolder,
    git::{Now, own_between},
};

fn run(folder: &Path, args: &[&str]) -> String {
    let own = ["-c", "user.name=p", "-c", "user.email=p@example.invalid"];
    git(folder, &[&own[..], &["-c", "commit.gpgsign=false"], args].concat()).unwrap()
}

/// A folder with these files in its first commit.
fn place(files: &[(&str, &str)]) -> TestFolder {
    let folder = TestFolder::new();
    run(&folder, &["init", "-q", "-b", "work"]);
    for (path, text) in files {
        fs::write(folder.join(path), text).unwrap();
    }
    run(&folder, &["add", "."]);
    run(&folder, &["commit", "-qm", "start"]);
    folder
}

/// All that changed since that moment, as if it were of an agent.
fn since(folder: &Path, then: &str) -> Own {
    let now = Now::of(folder).unwrap();
    Own::of(folder, &own_between(folder, then, &now.tree, None).unwrap()).unwrap()
}

fn commit(folder: &Path) {
    run(folder, &["add", "--all"]);
    run(folder, &["commit", "-qm", "of the agent"]);
}

#[test]
fn a_change_says_what_happened_to_its_file_and_which_version_it_is() {
    let folder = place(&[("a.txt", "one\n"), ("old.txt", "old\n"), ("same.txt", "same\n")]);
    let base = run(&folder, &["rev-parse", "HEAD"]).trim().to_owned();
    fs::write(folder.join("a.txt"), "two\n").unwrap();
    fs::write(folder.join("new.txt"), "new\n").unwrap();
    fs::write(folder.join("photo.png"), [0, 159, 146, 150]).unwrap();
    fs::remove_file(folder.join("old.txt")).unwrap();
    let own = since(&folder, &base);
    let told = Work(&folder).named_changes(&own).unwrap();
    let all: Vec<_> = told.iter().map(|c| (c.path.as_str(), c.state, c.is_binary)).collect();
    assert_eq!(
        all,
        [
            ("a.txt", FileState::Changed, false),
            ("new.txt", FileState::New, false),
            ("old.txt", FileState::Gone, false),
            ("photo.png", FileState::New, true),
        ]
    );
    let has_version: Vec<_> = told.iter().map(|c| !c.version.is_empty()).collect();
    assert_eq!(has_version, [true, true, false, true]);
    // What the person has seen is still seen once it is in a commit.
    commit(&folder);
    assert_eq!(Work(&folder).named_changes(&own).unwrap(), told);
}

#[test]
fn a_file_that_cannot_be_read_does_not_take_the_name_of_the_others() {
    let folder = place(&[("a.txt", "one\n"), ("b.txt", "two\n")]);
    let names = versions(&folder, &["a.txt", "gone.txt", "b.txt"]);
    let known = |path| run(&folder, &["rev-parse", &format!("HEAD:{path}")]).trim().to_owned();
    assert_eq!(names, [known("a.txt"), String::new(), known("b.txt")]);
}

#[test]
fn a_diff_brings_the_whole_file_with_both_numbers() {
    let before: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    let folder = place(&[("a.txt", &before)]);
    let after = before.replace("line 2\n", "").replace("line 20\n", "line 20\nand more\n");
    fs::write(folder.join("a.txt"), after).unwrap();
    let lines = Work(&folder).diff("HEAD", "a.txt").unwrap();
    assert_eq!(lines.iter().filter(|l| l.sign == '@').count(), 1, "nothing is left out");
    assert_eq!(lines.len(), 1 + 31);
    let of = |text: &str| {
        let l = lines.iter().find(|l| l.text == text).unwrap();
        (l.sign, l.was, l.n)
    };
    assert_eq!(of("line 1"), (' ', Some(1), Some(1)));
    assert_eq!(of("line 2"), ('-', Some(2), None));
    assert_eq!(of("line 20"), (' ', Some(20), Some(19)));
    assert_eq!(of("and more"), ('+', None, Some(20)));
    assert_eq!(of("line 30"), (' ', Some(30), Some(30)));
}

#[test]
fn of_a_file_that_is_too_big_only_what_is_near_its_changes_comes() {
    let long = "x".repeat(1023);
    let before: String = (0..1100).map(|_| format!("{long}\n")).collect();
    let folder = place(&[("big.txt", &before)]);
    fs::write(folder.join("big.txt"), before + "end\n").unwrap();
    assert_eq!(Work(&folder).diff("HEAD", "big.txt").unwrap().len(), 1 + 3 + 1);
    commit(&folder);
    let lines = Work(&folder).diff("HEAD~1", "big.txt").unwrap();
    assert_eq!(lines.len(), 1 + 3 + 1);
}

#[test]
fn a_line_is_followed_wherever_it_goes() {
    let before = "import kv\n\nconst key\n\nread {\n  get\n}\n\nsave\n";
    let folder = place(&[("a.ts", before)]);
    let copy = Work(&folder);
    let then = copy.version("a.ts").unwrap();
    assert_eq!(copy.lines_of(&then).unwrap()[2], "const key");
    let after = "const key\n\n// new\nread {\n  get\n}\n\nsave {\n  if (dates) set\n}\n";
    fs::write(folder.join("a.ts"), after).unwrap();
    let all = |work: &Work| {
        let moves = work.moves("a.ts", &then).unwrap().unwrap();
        (1..=9).map(|line| moves.follow(line)).collect::<Vec<_>>()
    };
    let expected = [
        (None, true),
        (None, true),
        (Some(1), false),
        (Some(2), false),
        (Some(4), false),
        (Some(5), false),
        (Some(6), false),
        (Some(7), false),
        (Some(8), true),
    ];
    assert_eq!(all(&copy), expected);
    commit(&folder);
    assert_eq!(all(&copy), expected);
    fs::remove_file(folder.join("a.ts")).unwrap();
    assert!(copy.moves("a.ts", &then).unwrap().is_none());
}

#[test]
fn a_line_whose_place_has_fewer_now_stays_in_it() {
    let moves = Moves(vec![Hunk { was: 2, were: 5, is: 2, are: 2 }]);
    let to: Vec<_> = [1, 2, 6, 7].iter().map(|line| moves.follow(*line)).collect();
    assert_eq!(to, [(Some(1), false), (Some(2), true), (Some(3), true), (Some(4), false)]);
}
