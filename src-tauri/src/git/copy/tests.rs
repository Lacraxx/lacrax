use super::*;
use crate::{
    common::TestFolder,
    common::system::link_folder,
    git::{
        Now, Work, as_they_are, beside, forget_copy, keys_in, loose_in, not_kept, own_between,
        put_loose,
    },
};

/// The folder of the person, and the place for a copy of it.
struct Place(TestFolder);

impl Place {
    fn new() -> Self {
        let p = Self(TestFolder::new());
        fs::create_dir_all(p.shop()).unwrap();
        run(&p.shop(), &["init", "-q", "-b", "work"]);
        p.write("a.txt", "a\n");
        p.write(".gitignore", "node_modules/\n.env\n.claude/\n");
        run(&p.shop(), &["add", "."]);
        run(&p.shop(), &["commit", "-qm", "start"]);
        p
    }
    fn shop(&self) -> PathBuf {
        self.0.join("shop")
    }
    fn copy(&self) -> PathBuf {
        self.0.join("copies/one")
    }
    fn write(&self, path: &str, text: &str) {
        fs::create_dir_all(self.shop().join(path).parent().unwrap()).unwrap();
        fs::write(self.shop().join(path), text).unwrap();
    }
    fn tree(&self) -> String {
        Now::of(&self.shop()).unwrap().tree.clone()
    }
    fn make(&self) -> String {
        let tree = self.tree();
        let source = source_of(&self.shop(), &tree).unwrap().unwrap();
        make_copy(&self.shop(), &self.copy(), &source, &tree).unwrap();
        tree
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        forget_copy(&self.copy());
    }
}

fn run(folder: &Path, args: &[&str]) -> String {
    let own = ["-c", "user.name=p", "-c", "user.email=p@example.invalid"];
    alone(folder, &[&own[..], &["-c", "commit.gpgsign=false"], args].concat()).unwrap()
}

fn read(path: PathBuf) -> String {
    fs::read_to_string(path).unwrap_or("nothing".into()).replace('\r', "")
}

#[test]
fn a_copy_has_the_files_as_they_are_now_and_the_history_of_the_person() {
    let p = Place::new();
    run(&p.shop(), &["tag", "v1"]);
    run(&p.shop(), &["remote", "add", "origin", "https://example.invalid/shop.git"]);
    p.write("a.txt", "a, and more\n");
    p.write("new.txt", "new\n");
    p.write("ready.txt", "ready\n");
    run(&p.shop(), &["add", "ready.txt"]);
    let before = run(&p.shop(), &["status", "--porcelain"]);
    let tree = p.make();
    let copy = p.copy();
    assert_eq!(read(copy.join("a.txt")), "a, and more\n");
    assert_eq!(read(copy.join("new.txt")), "new\n");
    // What its agent sees as git, which is not the one of the person.
    let says = |args: &[&str]| run(&copy, args);
    assert_eq!(says(&["log", "--format=%s", "work"]), "start");
    assert_eq!(says(&["branch", "--show-current"]), "work");
    assert_eq!(says(&["describe", "--tags"]), "v1");
    assert_eq!(says(&["remote"]), "", "from here nothing can be uploaded");
    assert_eq!(says(&["status", "--porcelain"]), "M a.txt\n?? new.txt\n?? ready.txt");
    says(&["add", "."]);
    says(&["commit", "-qm", "of the copy"]);
    assert_eq!(run(&p.shop(), &["log", "--all", "--format=%s"]), "start");
    assert_eq!(run(&p.shop(), &["status", "--porcelain"]), before, "theirs is as it was");
    assert_eq!(Now::of(&copy).unwrap().tree, tree, "it is all there");
}

#[test]
fn what_is_done_in_a_copy_is_seen_with_the_git_of_the_person_and_in_none_of_their_lists() {
    let p = Place::new();
    let tree = p.make();
    let index = fs::read(p.shop().join(".git/index")).unwrap();
    fs::write(p.copy().join("a.txt"), "other\n").unwrap();
    fs::write(p.copy().join("b.txt"), "b\n").unwrap();
    // As an agent could leave it in the git that it has.
    alone(&p.copy(), &["config", "core.fsmonitor", "touch ran.txt; false"]).unwrap();
    let now = Now::of(&p.copy()).unwrap().tree.clone();
    let own = own_between(&p.shop(), &tree, &now, None).unwrap();
    let own = crate::git::Own::of(&p.copy(), &own).unwrap();
    assert_eq!(own.files, ["a.txt", "b.txt"]);
    let changes = Work(&p.copy()).changes(&own).unwrap();
    assert_eq!(changes.iter().map(|c| (c.added, c.removed)).collect::<Vec<_>>(), [(1, 1), (1, 0)]);
    assert!(!p.copy().join("ran.txt").exists());
    assert_eq!(fs::read(p.shop().join(".git/index")).unwrap(), index);
    assert!(beside(&p.copy()).exists());
}

#[test]
fn a_folder_that_a_copy_would_not_be_like_has_none() {
    let p = Place::new();
    let has_one = || source_of(&p.shop(), &p.tree()).unwrap().is_some();
    assert!(has_one());
    run(&p.shop(), &["config", "core.sparseCheckout", "true"]);
    assert!(!has_one(), "a part of its files is not there");
    run(&p.shop(), &["config", "core.sparseCheckout", "false"]);
    let head = run(&p.shop(), &["rev-parse", "HEAD"]);
    let inside = format!("160000,{head},lib");
    run(&p.shop(), &["update-index", "--add", "--cacheinfo", &inside]);
    fs::create_dir_all(p.shop().join("lib")).unwrap();
    run(&p.shop().join("lib"), &["init", "-q"]);
    run(&p.shop().join("lib"), &["commit", "-q", "--allow-empty", "-m", "of another"]);
    assert!(!has_one(), "there is another repository inside");
}

#[test]
fn the_keys_and_what_an_ai_is_told_go_with_the_copy() {
    let p = Place::new();
    for (path, text) in [
        (".env", "KEY=1\n"),
        (".claude/settings.local.json", "{}"),
        (".claude/rules/tests.md", "Run them"),
        (".claude/worktrees/other/a.txt", "a"),
        ("node_modules/left/index.js", "left"),
        ("web/node_modules/right/index.js", "right"),
    ] {
        p.write(path, text);
    }
    let tree = p.make();
    let mut loose = loose_in(&p.shop(), &tree).unwrap();
    loose.sort();
    assert_eq!(loose, [".claude/rules/tests.md", ".claude/settings.local.json", ".env"]);
    put_loose(&p.shop(), &p.copy(), &loose).unwrap();
    assert_eq!(keys_in(&p.copy()).unwrap(), [".env"], "it is asked for there too");
    let was = as_they_are(&p.copy(), &loose);
    fs::write(p.copy().join(".env"), "KEY=2\n").unwrap();
    fs::remove_file(p.copy().join(".claude/rules/tests.md")).unwrap();
    let now = as_they_are(&p.copy(), &loose);
    let moved: Vec<_> = now.iter().filter(|x| !was.contains(x)).collect();
    assert_eq!(moved.len(), 2);
    assert!(moved.iter().any(|x| x.path == ".claude/rules/tests.md" && x.version.is_empty()));
    let mut modules = modules_in(&p.shop()).unwrap();
    modules.sort();
    assert_eq!(modules, ["node_modules", "web/node_modules"]);
    assert!(size_of(&p.shop(), &tree).unwrap() > 0);
}

#[test]
fn only_what_is_really_of_the_folder_can_come_from_a_copy() {
    let p = Place::new();
    for path in ["dist/a.js", "node_modules/left/index.js", "lib/b.js"] {
        p.write(path, "x");
    }
    p.write(".git/hooks/pre-commit", "x");
    fs::write(p.0.join("out.txt"), "x").unwrap();
    link_folder(&p.shop().join("linked"), &p.shop().join("lib"));
    let all = [
        "dist/a.js",
        "a.txt",
        "gone.txt",
        ".git/hooks/pre-commit",
        ".GIT/config",
        "../out.txt",
        "dist/../../out.txt",
        "linked/b.js",
        "dist",
    ];
    let all = all.map(str::to_owned).to_vec();
    let head = run(&p.shop(), &["rev-parse", "HEAD^{tree}"]);
    assert_eq!(not_kept(&p.shop(), &head, all).unwrap(), ["dist/a.js"]);
}
