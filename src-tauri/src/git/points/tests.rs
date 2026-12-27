use super::*;
use crate::{
    common::{TestFolder, system},
    git::{Work, create_worktree, save},
};
use std::path::PathBuf;

/// A repo of the person and the copy of a task, with an agent that is about to work in it.
struct Place(TestFolder);

impl Place {
    fn new() -> Self {
        let place = Self(TestFolder::new());
        fs::create_dir_all(place.repo()).unwrap();
        run(&place.repo(), &["init", "-q"]);
        for (path, text) in [("a.txt", "a\n"), ("old.txt", "old\n"), ("open/b.txt", "b\n")] {
            fs::create_dir_all(place.repo().join(path).parent().unwrap()).unwrap();
            fs::write(place.repo().join(path), text).unwrap();
        }
        fs::write(place.repo().join(".gitignore"), "/dist\n.env\n").unwrap();
        run(&place.repo(), &["add", "."]);
        run(&place.repo(), &["commit", "-qm", "start"]);
        fs::write(place.repo().join(".env"), "KEY=1\n").unwrap();
        create_worktree(&place.repo(), &place.copy(), "lacrax/x").unwrap();
        place
    }
    fn repo(&self) -> PathBuf {
        self.0.join("shop")
    }
    fn copy(&self) -> PathBuf {
        self.0.join("copy")
    }
    fn write(&self, path: &str, text: &str) {
        fs::create_dir_all(self.copy().join(path).parent().unwrap()).unwrap();
        fs::write(self.copy().join(path), text).unwrap();
    }
    /// Every file with what it says, also what git ignores.
    fn picture(&self) -> Vec<(String, String)> {
        let (mut all, mut folders) = (Vec::new(), vec![self.copy()]);
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if entry.file_name() == ".git" {
                } else if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(self.copy()).unwrap().to_string_lossy();
                    let name = name.replace('\\', "/");
                    all.push((name.clone(), self.read(&name)));
                }
            }
        }
        all.sort();
        all
    }
    fn read(&self, path: &str) -> String {
        // As git leaves them on this machine, like any other file of the copy.
        fs::read_to_string(self.copy().join(path)).unwrap().replace('\r', "")
    }
    fn now(&self) -> Now<'static> {
        let copy: &'static Path = Box::leak(self.copy().into_boxed_path());
        Now::of(&self.repo(), copy, "lacrax/x").unwrap()
    }
    fn point(&self, name: &str) -> String {
        let tree = self.now().tree.clone();
        keep(&self.repo(), ["task", name], &tree).unwrap();
        tree
    }
    /// Goes to a point, and says where it was.
    fn go(&self, point: &str) -> Res<String> {
        let now = self.now().covering(point)?;
        let was = now.tree.clone();
        now.go_to(point).map(|()| was)
    }
    fn tip(&self) -> String {
        run(&self.repo(), &["rev-parse", "lacrax/x"])
    }
}

fn run(folder: &Path, args: &[&str]) -> String {
    let own = "-c user.name=p -c user.email=p@example.invalid -c commit.gpgsign=false";
    let own: Vec<_> = own.split(' ').collect();
    git(folder, &[&own, args].concat()).unwrap().trim().to_owned()
}

#[test]
fn going_back_and_coming_again_leaves_every_file_as_it_was() {
    let p = Place::new();
    p.write("a.txt", "first\n");
    p.write("first.txt", "first\n");
    p.write("dist/built.js", "built\n");
    let (point, first) = (p.point("1"), p.picture());
    // Everything an agent can do, also with commits of its own.
    p.write("a.txt", "second\n");
    fs::remove_file(p.copy().join("first.txt")).unwrap();
    fs::remove_file(p.copy().join("old.txt")).unwrap();
    run(&p.copy(), &["add", "--all"]);
    run(&p.copy(), &["commit", "-qm", "of the agent"]);
    p.write("deep/new.txt", "second\n");
    let (tip, second) = (p.tip(), p.picture());

    let was = p.go(&point).unwrap();
    assert_eq!(p.picture(), first);
    assert_eq!(p.tip(), tip, "its branch did not move");
    p.go(&was).unwrap();
    assert_eq!(p.picture(), second);
}

#[test]
fn a_point_is_kept_and_nobody_sees_it_in_the_history() {
    let p = Place::new();
    p.write("only.txt", "only here\n");
    let point = p.point("1");
    let of_the_person = |args: &[&str]| run(&p.repo(), args);
    of_the_person(&["reflog", "expire", "--expire=now", "--all"]);
    of_the_person(&["gc", "-q", "--prune=now"]);
    assert_eq!(of_the_person(&["cat-file", "-p", &format!("{point}:only.txt")]), "only here");
    assert_eq!(of_the_person(&["log", "--all", "--format=%s"]), "start");
    assert_eq!(run(&p.copy(), &["diff", "--cached", "--name-only"]), "", "nothing got ready");
    forget_all(&p.repo(), "task").unwrap();
    assert_eq!(of_the_person(&["for-each-ref", "refs/lacrax"]), "");
}

#[test]
fn what_git_ignores_now_and_did_not_then_is_not_lost() {
    let p = Place::new();
    p.write("notes.log", "then\n");
    let point = p.point("1");
    p.write(".gitignore", "/dist\n.env\n*.log\n");
    p.write("notes.log", "since then\n");
    let since = p.picture();
    let was = p.go(&point).unwrap();
    assert!(p.picture().contains(&("notes.log".into(), "then\n".into())));
    p.go(&was).unwrap();
    assert_eq!(p.picture(), since);
}

#[test]
fn the_keys_of_the_person_are_in_no_point() {
    let p = Place::new();
    p.write(".gitignore", "/dist\n");
    let point = p.point("1");
    assert!(!run(&p.repo(), &["ls-tree", "-r", "--name-only", &point]).contains(".env"));
    p.write("a.txt", "second\n");
    p.go(&point).unwrap();
    assert_eq!(p.read(".env"), "KEY=1\n");
}

#[test]
fn a_file_that_somebody_has_open_leaves_everything_as_it_was() {
    let p = Place::new();
    p.write("a.txt", "first\n");
    p.write("open/b.txt", "first\n");
    p.write("gone.txt", "first\n");
    let point = p.point("1");
    for path in ["a.txt", "open/b.txt", "z.txt"] {
        p.write(path, "second\n");
    }
    fs::remove_file(p.copy().join("gone.txt")).unwrap();
    let before = p.picture();
    let open = system::in_use(&p.copy().join("open/b.txt"));
    let e = p.go(&point).unwrap_err();
    assert_eq!((e.reason, e.detail.as_str()), (Reason::FileInUse, "open/b.txt"));
    assert_eq!(p.picture(), before);
    drop(open);
    p.go(&point).unwrap();
    assert_eq!(p.read("open/b.txt"), "first\n");
}

#[test]
fn a_way_says_what_goes_and_what_comes_back() {
    let p = Place::new();
    let point = p.point("1");
    p.write("a.txt", "second\n");
    p.write("new.txt", "second\n");
    fs::remove_file(p.copy().join("old.txt")).unwrap();
    let way = way(&p.copy(), &p.now().tree, &point).unwrap();
    assert_eq!(
        (way.gone, way.back),
        (vec!["new.txt".into()], vec!["a.txt".into(), "old.txt".into()])
    );
}

#[test]
fn a_file_deleted_in_a_commit_and_back_again_is_told_once() {
    let p = Place::new();
    let base = p.tip();
    run(&p.copy(), &["rm", "-q", "old.txt"]);
    run(&p.copy(), &["commit", "-qm", "of the agent"]);
    let told = || {
        let (copy, work) = (p.copy(), |w: &Work| w.changes(&base).unwrap());
        work(&Work::Copy(&copy))
            .into_iter()
            .map(|c| (c.path, c.added, c.removed))
            .collect::<Vec<_>>()
    };
    assert_eq!(told(), [("old.txt".to_owned(), 0, 1)]);
    p.write("old.txt", "old\n");
    assert_eq!(told(), [], "it is as it was");
    p.write("old.txt", "old\nand more\n");
    assert_eq!(told(), [("old.txt".to_owned(), 1, 0)]);
    let lines = Work::Copy(&p.copy()).diff(&base, "old.txt").unwrap();
    let signs: String = lines.iter().map(|l| l.sign).collect();
    assert_eq!(signs, "@ +");
}

#[test]
fn a_branch_without_commits_has_points_too() {
    let p = Place::new();
    run(&p.copy(), &["checkout", "-q", "--orphan", "empty"]);
    p.write("a.txt", "first\n");
    let point = p.point("1");
    p.write("a.txt", "second\n");
    save(&p.repo(), &p.copy(), "lacrax/x", "x").unwrap();
    p.go(&point).unwrap();
    assert_eq!(p.read("a.txt"), "first\n");
}
