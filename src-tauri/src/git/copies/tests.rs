use super::*;
use crate::{
    common::TestFolder,
    git::{MAX_BYTES, Work, is_worktree},
};
use std::{path::PathBuf, time::SystemTime};

/// A repo of the person and the copy of a task, with something the agent left unsaved.
struct Place(TestFolder);

impl Place {
    fn new() -> Self {
        let place = Self(TestFolder::new());
        fs::create_dir_all(place.repo()).unwrap();
        place.at_repo(&["init", "-q"]);
        fs::write(place.repo().join("a.txt"), "a\n").unwrap();
        place.at_repo(&["add", "."]);
        place.at_repo(&["commit", "-qm", "start"]);
        place.at_repo(&["branch", "of-the-person"]);
        create_worktree(&place.repo(), &place.copy(), "lacrax/x").unwrap();
        fs::write(place.copy().join("new.txt"), "new\n").unwrap();
        place
    }
    fn repo(&self) -> PathBuf {
        self.0.join("shop")
    }
    fn copy(&self) -> PathBuf {
        self.0.join("copy")
    }
    fn at_repo(&self, args: &[&str]) -> String {
        run(&self.repo(), args)
    }
    fn at_copy(&self, args: &[&str]) -> String {
        run(&self.copy(), args)
    }
    fn save(&self) {
        save(&self.repo(), &self.copy(), "lacrax/x", "the title").unwrap();
    }
    fn saved(&self) -> Vec<String> {
        Work::branch(&self.repo(), "lacrax/x").files().unwrap()
    }
    fn commits(&self) -> usize {
        self.at_repo(&["rev-list", "--count", "lacrax/x"]).parse().unwrap()
    }
}

fn run(folder: &Path, args: &[&str]) -> String {
    // Unsigned: a person who signs would be asked for the password of their key
    let own = "-c user.name=p -c user.email=p@example.invalid -c commit.gpgsign=false";
    let own: Vec<_> = own.split(' ').collect();
    git(folder, &[&own, args].concat()).unwrap().trim().to_owned()
}

#[test]
fn what_is_saved_twice_is_one_commit_and_nothing_new_is_none() {
    let p = Place::new();
    p.save();
    p.save();
    assert_eq!((p.commits(), p.saved().join(" ").as_str()), (2, "a.txt new.txt"));
    assert_eq!(p.at_copy(&["status", "--porcelain"]), "");
}

#[test]
fn work_done_in_another_branch_ends_in_its_own_and_moves_no_other() {
    let p = Place::new();
    // The agent made a branch of its own, and left part of the work without a commit.
    p.at_copy(&["checkout", "-qb", "feature"]);
    p.at_copy(&["add", "."]);
    p.at_copy(&["commit", "-qm", "mine"]);
    fs::write(p.copy().join("late.txt"), "late\n").unwrap();
    let feature = p.at_repo(&["rev-parse", "feature"]);
    p.save();
    p.save();
    assert_eq!((p.commits(), p.saved().join(" ").as_str()), (3, "a.txt late.txt new.txt"));
    assert_eq!(p.at_repo(&["rev-parse", "feature"]), feature);
}

#[test]
fn work_done_from_a_branch_of_the_person_keeps_both_histories() {
    let p = Place::new();
    p.at_copy(&["add", "."]);
    p.at_copy(&["commit", "-qm", "before leaving"]);
    let first = p.at_repo(&["rev-parse", "lacrax/x"]);
    p.at_repo(&["checkout", "-q", "of-the-person"]);
    p.at_repo(&["commit", "-q", "--allow-empty", "-m", "of the person"]);
    p.at_repo(&["checkout", "-q", "--detach"]);
    p.at_copy(&["checkout", "-q", "of-the-person"]);
    fs::write(p.copy().join("late.txt"), "late\n").unwrap();
    let theirs = p.at_repo(&["rev-parse", "of-the-person"]);
    p.save();
    p.save();
    // What it shows is what the person saw, and what was there before can still be reached.
    assert_eq!(p.saved(), ["a.txt", "late.txt"]);
    assert_eq!(p.at_repo(&["rev-parse", "lacrax/x^1", "lacrax/x^2"]), format!("{first}\n{theirs}"));
    assert_eq!(p.at_repo(&["rev-parse", "of-the-person"]), theirs);
}

#[test]
fn the_keys_of_the_person_are_not_saved_even_if_the_agent_stops_ignoring_them() {
    let p = Place::new();
    fs::write(p.repo().join(".gitignore"), ".env\n").unwrap();
    for file in [".env", ".env.example", ".gitignore"] {
        fs::write(p.copy().join(file), "").unwrap();
    }
    p.save();
    assert_eq!(p.saved(), [".env.example", ".gitignore", "a.txt", "new.txt"]);
    // Nor does it look like something is left to save.
    p.save();
    assert_eq!(p.commits(), 2);
}

#[test]
fn a_branch_that_the_person_has_open_is_told_from_any_other_failure() {
    let p = Place::new();
    p.save();
    take_out(&p.repo(), &p.copy(), &p.0.join("out")).unwrap();
    p.at_repo(&["checkout", "-q", "lacrax/x"]);
    let e = restore_worktree(&p.repo(), &p.copy(), "lacrax/x").unwrap_err();
    assert!(e.reason == Reason::BranchInUse && e.detail.ends_with("shop"), "{e:?}");
    p.at_repo(&["checkout", "-q", "of-the-person"]);
    restore_worktree(&p.repo(), &p.copy(), "lacrax/x").unwrap();
    assert!(p.copy().join("new.txt").exists());
}

#[test]
fn a_copy_that_cannot_be_made_deletes_only_the_branch_made_for_it() {
    let p = Place::new();
    let failed = |branch: &str| {
        // Its place is taken by a file.
        let target = p.repo().join("a.txt");
        create_worktree(&p.repo(), &target, branch).unwrap_err().reason
    };
    assert_eq!(failed("of-the-person"), Reason::WorktreeFailed);
    assert!(branch_exists(&p.repo(), "of-the-person"));
    assert_eq!(failed("lacrax/y"), Reason::WorktreeFailed);
    assert!(!branch_exists(&p.repo(), "lacrax/y"));
}

#[test]
fn a_renamed_branch_is_made_again() {
    let p = Place::new();
    p.at_copy(&["branch", "-m", "better-name"]);
    p.save();
    assert_eq!(p.saved(), ["a.txt", "new.txt"]);
}

#[test]
fn an_old_lock_does_not_leave_the_task_open_for_ever() {
    let p = Place::new();
    let lock = p.copy().join(p.at_copy(&["rev-parse", "--git-path", "index.lock"]));
    let file = fs::File::create(&lock).unwrap();
    // One of now belongs to somebody.
    assert!(save(&p.repo(), &p.copy(), "lacrax/x", "the title").is_err());
    file.set_modified(SystemTime::now() - Duration::from_secs(120)).unwrap();
    drop(file);
    p.save();
    assert_eq!(p.saved(), ["a.txt", "new.txt"]);
}

#[test]
fn another_repo_inside_is_noticed_since_git_does_not_keep_it() {
    let p = Place::new();
    assert!(!holds_a_repo(&p.copy()).unwrap());
    let inside = p.copy().join("inside");
    fs::create_dir(&inside).unwrap();
    run(&inside, &["init", "-q"]);
    run(&inside, &["commit", "-q", "--allow-empty", "-m", "x"]);
    // Git refuses to add one that has no commits yet.
    let started = p.copy().join("started");
    fs::create_dir(&started).unwrap();
    run(&started, &["init", "-q"]);
    fs::write(started.join("b.txt"), "b\n").unwrap();
    p.save();
    assert!(holds_a_repo(&p.copy()).unwrap());
    assert_eq!(p.saved(), ["a.txt", "new.txt"]);
}

#[test]
fn the_keys_are_told_apart_even_when_they_look_like_a_file_that_is_gone() {
    let p = Place::new();
    fs::write(p.repo().join(".gitignore"), ".env\n").unwrap();
    fs::rename(p.copy().join("a.txt"), p.copy().join(".env")).unwrap();
    p.save();
    assert_eq!(p.saved(), ["new.txt"]);
}

#[test]
fn work_left_in_a_branch_without_commits_is_saved_too() {
    let p = Place::new();
    p.at_copy(&["checkout", "-q", "--orphan", "pages"]);
    p.save();
    p.save();
    assert_eq!((p.commits(), p.saved().join(" ").as_str()), (2, "a.txt new.txt"));
}

#[test]
fn a_branch_that_the_person_has_open_never_moves_under_them() {
    let p = Place::new();
    p.at_copy(&["checkout", "-qb", "feature"]);
    p.at_repo(&["checkout", "-q", "lacrax/x"]);
    let e = save(&p.repo(), &p.copy(), "lacrax/x", "the title").unwrap_err();
    assert!(e.reason == Reason::BranchInUse && e.detail.ends_with("shop"), "{e:?}");
    assert_eq!((p.commits(), p.at_repo(&["status", "--porcelain"]).as_str()), (1, ""));
    p.at_repo(&["checkout", "-q", "of-the-person"]);
    p.save();
    assert_eq!(p.saved(), ["a.txt", "new.txt"]);
}

#[test]
fn a_copy_that_was_already_there_is_not_taken_for_a_failed_one() {
    let p = Place::new();
    assert!(create_worktree(&p.repo(), &p.copy(), "lacrax/y").is_err());
    assert!(p.copy().join("new.txt").exists());
}

#[test]
fn a_folder_that_is_no_copy_is_told_apart_from_the_repo_around_it() {
    let p = Place::new();
    let inside = p.repo().join("inside");
    fs::create_dir(&inside).unwrap();
    assert!(is_worktree(&p.copy()) && !is_worktree(&inside) && !is_worktree(&p.0));
}

#[test]
fn a_branch_reads_as_strictly_as_a_copy() {
    let p = Place::new();
    fs::write(p.copy().join("big.txt"), "x".repeat(MAX_BYTES as usize + 1)).unwrap();
    fs::write(p.copy().join("bytes.bin"), [0, 159, 146, 150]).unwrap();
    p.save();
    let (copy, repo) = (p.copy(), p.repo());
    for work in [Work::Copy(&copy), Work::branch(&repo, "lacrax/x")] {
        let why = |path: &str| work.read(path).unwrap_err().reason;
        assert_eq!(why("big.txt"), Reason::FileTooBig);
        assert_eq!(why("bytes.bin"), Reason::FileBinary);
        assert_eq!(why("nothing.txt"), Reason::FileUnreadable);
        assert!(work.read("../shop/a.txt").is_err());
    }
}
