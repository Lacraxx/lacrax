use super::*;
use crate::{
    common::TestFolder,
    git::{Now, Work},
};
use std::fs;

/// The folder of the person, with an agent that is about to work in it.
struct Place(TestFolder);

impl Place {
    fn new() -> Self {
        let p = Self(TestFolder::new());
        p.run(&["init", "-q", "-b", "develop"]);
        for path in ["cart.ts", "notes.md", "old.ts", "[id].ts"] {
            p.write(path, "one\ntwo\n");
        }
        p.commit("start");
        p
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
    /// With the date of a commit that somebody made a while ago.
    fn run_then(&self, args: &[&str], date: &str) -> String {
        let own = "-c user.name=p -c user.email=p@example.invalid -c commit.gpgsign=false";
        let mut c = crate::git::command(&self.0);
        c.args(own.split(' ')).args(args);
        if !date.is_empty() {
            c.env("GIT_COMMITTER_DATE", date);
        }
        let s = c.output().unwrap();
        assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
        String::from_utf8_lossy(&s.stdout).trim().to_owned()
    }
    fn run(&self, args: &[&str]) -> String {
        self.run_then(args, "")
    }
    fn commit(&self, name: &str) -> String {
        self.run(&["add", "--all"]);
        self.run(&["commit", "-qm", name]);
        self.head()
    }
    fn head(&self) -> String {
        self.run(&["rev-parse", "HEAD"])
    }
    fn tree(&self) -> String {
        Now::of(&self.0).unwrap().tree.clone()
    }
    /// What Ana had committed an hour ago, in another branch.
    fn ana(&self, change: impl Fn()) {
        self.run(&["switch", "-qc", "ana"]);
        change();
        self.run(&["add", "--all"]);
        self.run_then(&["commit", "-qm", "of ana"], &format!("@{} +0000", now() - 3600));
        self.run(&["switch", "-q", "develop"]);
    }
}

fn now() -> i64 {
    crate::common::now() / 1000
}

fn names(all: &[Before]) -> Vec<&str> {
    all.iter().map(|b| b.path.as_str()).collect()
}

#[test]
fn only_what_changed_since_then_is_of_the_agent() {
    let p = Place::new();
    // What the person had halfway before asking for anything.
    p.write("notes.md", "mine\n");
    let then = p.tree();
    p.write("cart.ts", "one\nthree\n");
    p.write("new.ts", "new\n");
    fs::remove_file(p.0.join("old.ts")).unwrap();
    let own = own_between(&p.0, &then, &p.tree(), None).unwrap();
    assert_eq!(names(&own), ["cart.ts", "new.ts", "old.ts"]);
    let work = Own::of(&p.0, &own).unwrap();
    let told = |work: &Own| {
        let all = Work(&p.0).changes(work).unwrap().into_iter();
        all.map(|c| (c.path, c.added, c.removed)).collect::<Vec<_>>()
    };
    let expected = [("cart.ts".to_owned(), 1, 1), ("new.ts".into(), 1, 0), ("old.ts".into(), 0, 2)];
    assert_eq!(told(&work), expected);
    // The person goes on with theirs, and commits it all: the work of the agent is the same.
    p.write("notes.md", "mine, and more\n");
    p.commit("all of it");
    assert_eq!(told(&work), expected);
}

#[test]
fn what_others_did_is_not_of_whoever_brings_it() {
    let p = Place::new();
    p.ana(|| {
        p.write("cart.ts", "zero\none\ntwo\n");
        p.write("ana.ts", "ana\n");
    });
    let (then, head) = (p.tree(), p.head());
    p.run(&["merge", "-q", "--ff-only", "ana"]);
    p.write("cart.ts", "zero\none\nthree\n");
    p.write("own.ts", "own\n");
    let came = brought(&p.0, &head, now()).unwrap();
    let own = own_between(&p.0, &then, &p.tree(), Some((&head, &came))).unwrap();
    assert_eq!(names(&own), ["cart.ts", "own.ts"]);
    // Of a file that both changed, it did only what it wrote on top.
    let work = Own::of(&p.0, &own).unwrap();
    let cart = &Work(&p.0).changes(&work).unwrap()[0];
    assert_eq!((cart.added, cart.removed), (1, 1));
    // As it was before that, nothing of hers is lost. As it was before she came, it is.
    let would_undo = |files: &[Before]| would_undo(&p.0, &head, &came, files).unwrap();
    assert!(!would_undo(&own));
    assert!(would_undo(&own_between(&p.0, &then, &p.tree(), None).unwrap()));
}

#[test]
fn its_own_commits_bring_nothing_of_others() {
    let p = Place::new();
    let head = p.head();
    p.write("cart.ts", "one\nthree\n");
    p.commit("of the agent");
    assert_eq!(brought(&p.0, &head, now() - 60), None);
    assert_eq!(brought(&p.0, &p.head(), now()), None);
}

#[test]
fn some_files_go_back_and_the_rest_stays() {
    let p = Place::new();
    let then = p.tree();
    for path in ["cart.ts", "[id].ts", "new.ts"] {
        p.write(path, "of the agent\n");
    }
    fs::remove_file(p.0.join("old.ts")).unwrap();
    let own = own_between(&p.0, &then, &p.tree(), None).unwrap();
    // Meanwhile the person writes in two of theirs, and has one ready for a commit.
    p.write("notes.md", "mine\n");
    p.run(&["add", "notes.md", "cart.ts"]);
    p.write("todo.md", "mine\n");
    let now = Now::of(&p.0).unwrap();
    let back = now.with(&own).unwrap();
    now.go_to(&back).unwrap();
    let read = |path: &str| fs::read_to_string(p.0.join(path)).unwrap().replace('\r', "");
    for path in ["cart.ts", "[id].ts", "old.ts"] {
        assert_eq!(read(path), "one\ntwo\n", "{path}");
    }
    assert!(!p.0.join("new.ts").exists());
    assert_eq!((read("notes.md"), read("todo.md")), ("mine\n".into(), "mine\n".into()));
    let left = p.run(&["status", "--porcelain"]);
    assert_eq!(left, "M  notes.md\n?? todo.md", "what was ready of theirs is still ready");
}

#[test]
fn each_file_is_as_it_was_the_first_time() {
    let before = |path: &str, version: &str| Before {
        path: path.into(),
        mode: "100644".into(),
        version: version.into(),
    };
    let all = first_of([before("a", "1"), before("b", "1"), before("a", "2")]);
    assert_eq!(all, [before("a", "1"), before("b", "1")]);
}

#[test]
fn going_to_a_branch_that_is_behind_is_no_work_of_its_own() {
    let p = Place::new();
    p.run(&["switch", "-qc", "feature"]);
    p.write("cart.ts", "one\nthree\n");
    p.write("feature.ts", "new\n");
    p.run(&["add", "--all"]);
    p.run_then(&["commit", "-qm", "before"], &format!("@{} +0000", now() - 3600));
    let (then, head) = (p.tree(), p.head());
    // Its files are then those of the other branch, but for what it wrote there.
    p.run(&["switch", "-q", "develop"]);
    p.write("notes.md", "own\n");
    let came = brought(&p.0, &head, now() + 1);
    let came = came.as_deref().map(|commit| (head.as_str(), commit));
    let own = own_between(&p.0, &then, &p.tree(), came).unwrap();
    assert_eq!(names(&own), ["notes.md"]);
    // Going back there would write over what the other branch has.
    let version = p.run(&["rev-parse", "feature:cart.ts"]);
    let before = Before { path: "cart.ts".into(), mode: "100644".into(), version };
    assert!(would_undo(&p.0, &head, came.unwrap().1, &[before]).unwrap());
}
