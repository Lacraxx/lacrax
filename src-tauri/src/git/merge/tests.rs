use super::*;
use crate::{
    common::{TestFolder, system},
    git::{create_worktree, open_elsewhere, save},
};
use std::{fs, path::PathBuf};

/// The folder of the person in "develop", and the copy of a task.
struct Place(TestFolder);

impl Place {
    fn new() -> Self {
        let p = Self(TestFolder::new());
        fs::create_dir_all(p.repo()).unwrap();
        p.run(&["init", "-q", "-b", "develop"]);
        p.write("a.txt", "one\ntwo\nthree\n");
        p.write(".gitignore", "local.db\ndist\n");
        p.commit();
        create_worktree(&p.repo(), &p.copy(), "lacrax/x").unwrap();
        p
    }
    fn repo(&self) -> PathBuf {
        self.0.join("shop")
    }
    fn copy(&self) -> PathBuf {
        self.0.join("copy")
    }
    fn run(&self, args: &[&str]) -> String {
        let own = "-c user.name=p -c user.email=p@example.invalid -c commit.gpgsign=false";
        let own: Vec<_> = own.split(' ').collect();
        git(&self.repo(), &[&own, args].concat()).unwrap().trim().to_owned()
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.repo().join(path), text).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.repo().join(path)).unwrap().replace('\r', "")
    }
    fn commit(&self) {
        self.run(&["add", "."]);
        self.run(&["commit", "-qm", "of the person"]);
    }
    /// What the agent leaves in its branch.
    fn agent(&self, path: &str, text: &str) {
        fs::write(self.copy().join(path), text).unwrap();
        git(&self.copy(), &["add", "--force", path]).unwrap();
        save(&self.repo(), &self.copy(), "lacrax/x", "x").unwrap();
    }
    fn fit(&self) -> (Fit, Vec<String>) {
        let check = check_merge(&self.repo(), "lacrax/x").unwrap();
        (check.fit, check.files)
    }
    fn merge(&self) -> Res<()> {
        merge(&self.repo(), "lacrax/x", "develop")
    }
    /// Everything of the person that a merge that is refused must leave as it was.
    fn picture(&self) -> [String; 3] {
        [
            self.run(&["rev-parse", "HEAD"]),
            self.run(&["status", "--porcelain", "--ignored"]),
            self.read("a.txt"),
        ]
    }
    fn refuses(&self, fit: Fit, files: &[&str], reason: Reason) {
        let before = self.picture();
        assert_eq!(self.fit(), (fit, files.iter().map(|f| f.to_string()).collect()));
        assert_eq!(self.merge().unwrap_err().reason, reason);
        assert_eq!(self.picture(), before, "it touched the folder");
    }
}

#[test]
fn the_changes_arrive_ready_and_the_commit_is_of_the_person() {
    let p = Place::new();
    p.agent("a.txt", "one\ntwo\nTHREE\n");
    p.agent("new.txt", "new\n");
    // The person went on, in other lines.
    p.write("b.txt", "mine\n");
    p.commit();
    let head = p.run(&["rev-parse", "HEAD"]);
    assert_eq!(p.fit(), (Fit::Ready, vec![]));
    p.merge().unwrap();
    assert_eq!(p.run(&["rev-parse", "HEAD"]), head, "it made a commit");
    assert_eq!(p.run(&["status", "--porcelain"]), "M  a.txt\nA  new.txt");
    assert_eq!((p.read("a.txt"), p.read("b.txt")), ("one\ntwo\nTHREE\n".into(), "mine\n".into()));
    assert_eq!(p.fit().0, Fit::Placed);
    // Still there while the person corrects something before the commit.
    p.write("new.txt", "better\n");
    assert_eq!(p.fit().0, Fit::Placed);
    p.merge().unwrap();
    assert_eq!(p.read("new.txt"), "better\n", "merged twice, it lost what the person wrote");
}

#[test]
fn it_knows_what_is_already_in_however_it_got_there() {
    let p = Place::new();
    p.agent("a.txt", "one\ntwo\nTHREE\n");
    p.merge().unwrap();
    p.commit();
    assert_eq!(p.fit().0, Fit::Merged);
    p.write("b.txt", "later\n");
    p.commit();
    assert_eq!(p.fit().0, Fit::Merged);
    // Undone by the person: it can be asked for again.
    p.write("a.txt", "one\ntwo\nthree\n");
    p.commit();
    assert_eq!(p.fit().0, Fit::Ready);
}

#[test]
fn a_clash_names_its_files() {
    let p = Place::new();
    p.agent("a.txt", "one\nAGENT\nthree\n");
    p.write("a.txt", "one\nPERSON\nthree\n");
    p.commit();
    p.refuses(Fit::Clash, &["a.txt"], Reason::MergeClash);
}

#[test]
fn what_the_person_has_with_no_commit_is_never_mixed() {
    let p = Place::new();
    p.agent("new.txt", "new\n");
    p.write("a.txt", "half written");
    p.refuses(Fit::Changed, &["a.txt"], Reason::FolderChanged);
    p.run(&["add", "a.txt"]);
    p.refuses(Fit::Changed, &["a.txt"], Reason::FolderChanged);
}

#[test]
fn a_file_that_git_does_not_keep_is_never_written_over() {
    for (path, theirs) in [("local.db", "local.db"), ("notes.txt", "notes.txt")] {
        let p = Place::new();
        p.agent(path, "of the agent\n");
        p.write(theirs, "of the person\n");
        p.refuses(Fit::InTheWay, &[path], Reason::FilesInTheWay);
        assert_eq!(p.read(theirs), "of the person\n");
    }
    // A file where the person has a folder, and the other way around.
    let p = Place::new();
    p.agent("dist", "of the agent\n");
    fs::create_dir(p.repo().join("dist")).unwrap();
    p.write("dist/mine.txt", "of the person\n");
    p.refuses(Fit::InTheWay, &["dist"], Reason::FilesInTheWay);
    assert_eq!(p.read("dist/mine.txt"), "of the person\n");

    let p = Place::new();
    fs::create_dir(p.copy().join("dist")).unwrap();
    p.agent("dist/a.txt", "of the agent\n");
    p.write("dist", "of the person\n");
    p.refuses(Fit::InTheWay, &["dist/a.txt"], Reason::FilesInTheWay);
    assert_eq!(p.read("dist"), "of the person\n");
}

#[test]
fn what_git_was_told_not_to_look_at_is_not_written_over() {
    for mark in ["--assume-unchanged", "--skip-worktree"] {
        let p = Place::new();
        p.agent("a.txt", "of the agent\n");
        p.run(&["update-index", mark, "a.txt"]);
        p.write("a.txt", "of the person\n");
        p.refuses(Fit::InTheWay, &["a.txt"], Reason::FilesInTheWay);
    }
}

#[test]
fn a_merge_that_cannot_end_takes_back_what_it_wrote() {
    let p = Place::new();
    p.write("gone.txt", "gone\n");
    fs::create_dir(p.repo().join("open")).unwrap();
    p.write("open/a.txt", "open\n");
    p.commit();
    git(&p.copy(), &["reset", "-q", "--hard", "develop"]).unwrap();
    for path in ["a.txt", "b/new.txt", "open/a.txt", "z.txt"] {
        fs::create_dir_all(p.copy().join("b")).unwrap();
        p.agent(path, "of the agent\n");
    }
    fs::remove_file(p.copy().join("gone.txt")).unwrap();
    save(&p.repo(), &p.copy(), "lacrax/x", "x").unwrap();
    let before = p.picture();
    let open = system::in_use(&p.repo().join("open/a.txt"));
    assert_eq!(p.merge().unwrap_err().reason, Reason::MergeFailed);
    assert_eq!(p.picture(), before);
    drop(open);
    p.merge().unwrap();
    assert_eq!(p.read("open/a.txt"), "of the agent\n");
}

#[test]
fn undoing_leaves_what_the_person_has_just_written() {
    let p = Place::new();
    p.agent("a.txt", "of the agent\n");
    let (_, trees) = look(&p.repo(), "lacrax/x").unwrap();
    p.write("a.txt", "of the person\n");
    undo(&p.repo(), &trees).unwrap();
    assert_eq!(p.read("a.txt"), "of the person\n");
}

#[test]
fn looking_does_not_take_the_lock_of_the_person() {
    let p = Place::new();
    p.agent("new.txt", "new\n");
    let index = p.repo().join(".git/index");
    // Written again with the same text: git would like to note it down.
    p.write("a.txt", "one\ntwo\nthree\n");
    let before = fs::metadata(&index).unwrap().modified().unwrap();
    assert_eq!(p.fit().0, Fit::Ready);
    assert_eq!(fs::metadata(&index).unwrap().modified().unwrap(), before);
}

#[test]
fn what_others_did_is_not_told_as_of_the_agent() {
    let p = Place::new();
    let base = p.run(&["rev-parse", "HEAD"]);
    let now = || moved_base(&p.repo(), &p.copy(), &base, "develop");
    p.agent("a.txt", "one\nAGENT\nthree\n");
    p.write("theirs.txt", "theirs\n");
    p.commit();
    assert_eq!(now(), base, "the agent has not brought it yet");
    git(
        &p.copy(),
        &[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "merge",
            "-q",
            "develop",
        ],
    )
    .unwrap();
    assert_eq!(now(), p.run(&["rev-parse", "develop"]));
    // With an older branch open, it stays where it was.
    p.run(&["switch", "-qc", "old", &base]);
    assert_eq!(now(), p.run(&["rev-parse", "develop"]));
    assert_eq!(
        moved_base(&p.repo(), &p.copy(), &p.run(&["rev-parse", "develop"]), ""),
        p.run(&["rev-parse", "develop"])
    );
}

#[test]
fn it_goes_only_to_the_branch_that_the_person_saw() {
    let p = Place::new();
    p.agent("new.txt", "new\n");
    p.run(&["switch", "-qc", "other"]);
    let e = p.merge().unwrap_err();
    assert_eq!((e.reason, e.detail.as_str()), (Reason::OtherBranchOpen, "other"));
    p.run(&["switch", "-q", "--detach"]);
    p.refuses(Fit::NoBranch, &[], Reason::NoBranchOpen);
}

#[test]
fn a_hook_that_comes_from_the_agent_does_not_run() {
    let p = Place::new();
    p.run(&["config", "core.hooksPath", ".husky"]);
    let ran = p.0.join("ran");
    fs::create_dir(p.copy().join(".husky")).unwrap();
    for hook in ["post-index-change", "post-merge", "post-checkout"] {
        let ran = ran.to_string_lossy().replace('\\', "/");
        let path = format!(".husky/{hook}");
        let script = format!("#!/bin/sh\necho {hook} >> '{ran}'\n");
        system::write_hook(&p.copy().join(&path), &script);
        p.agent(&path, &script);
    }
    p.merge().unwrap();
    let ran = fs::read_to_string(ran).unwrap_or_default();
    assert_eq!(ran, "", "it ran with no permission");
}

#[test]
fn a_branch_is_deleted_also_with_its_copy_there_but_not_if_the_person_has_it_open() {
    let p = Place::new();
    p.agent("new.txt", "new\n");
    assert_eq!(open_elsewhere(&p.repo(), "lacrax/x", &p.copy()).unwrap(), None);
    delete_branch(&p.repo(), "lacrax/x").unwrap();
    delete_branch(&p.repo(), "lacrax/x").unwrap();
    assert_eq!(p.run(&["branch", "--format=%(refname:short)"]), "develop");
    assert_eq!(check_merge(&p.repo(), "lacrax/x").unwrap_err().reason, Reason::BranchMissing);
    p.run(&["switch", "-qc", "lacrax/y"]);
    assert!(open_elsewhere(&p.repo(), "lacrax/y", &p.copy()).unwrap().is_some());
}
