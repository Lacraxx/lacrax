use super::*;
use crate::{
    common::{TestFolder, system},
    git::{Own, Work, ask, own_between},
};
use std::path::PathBuf;

/// The folder of the person, with an agent that is about to work in it.
struct Place(TestFolder);

impl Place {
    fn new() -> Self {
        let place = Self(TestFolder::new());
        run(&place.0, &["init", "-q", "-b", "work"]);
        for (path, text) in [("a.txt", "a\n"), ("old.txt", "old\n"), ("open/b.txt", "b\n")] {
            place.write(path, text);
        }
        place.write(".gitignore", "/dist\n.env\n");
        run(&place.0, &["add", "."]);
        run(&place.0, &["commit", "-qm", "start"]);
        place.write(".env", "KEY=1\n");
        place
    }
    fn folder(&self) -> PathBuf {
        self.0.to_path_buf()
    }
    fn write(&self, path: &str, text: &str) {
        fs::create_dir_all(self.folder().join(path).parent().unwrap()).unwrap();
        fs::write(self.folder().join(path), text).unwrap();
    }
    /// Every file with what it says, also what git ignores.
    fn picture(&self) -> Vec<(String, String)> {
        let (mut all, mut folders) = (Vec::new(), vec![self.folder()]);
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if entry.file_name() == ".git" {
                } else if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(self.folder()).unwrap().to_string_lossy();
                    let name = name.replace('\\', "/");
                    all.push((name.clone(), self.read(&name)));
                }
            }
        }
        all.sort();
        all
    }
    fn read(&self, path: &str) -> String {
        // As git leaves them on this machine, like any other file of the folder.
        fs::read_to_string(self.folder().join(path)).unwrap().replace('\r', "")
    }
    fn now(&self) -> Now<'static> {
        let folder: &'static Path = Box::leak(self.folder().into_boxed_path());
        Now::of(folder).unwrap()
    }
    fn point(&self, name: &str) -> String {
        let tree = self.now().tree.clone();
        keep(&self.folder(), ["task", name], &tree).unwrap();
        tree
    }
    /// Goes to a point, and says where it was.
    fn go(&self, point: &str) -> Res<String> {
        let now = self.now().covering(point)?;
        let was = now.tree.clone();
        now.go_to(point).map(|()| was)
    }
    fn tip(&self) -> String {
        run(&self.folder(), &["rev-parse", "work"])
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
    fs::remove_file(p.folder().join("first.txt")).unwrap();
    fs::remove_file(p.folder().join("old.txt")).unwrap();
    run(&p.folder(), &["add", "--all"]);
    run(&p.folder(), &["commit", "-qm", "of the agent"]);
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
    let of_the_person = |args: &[&str]| run(&p.folder(), args);
    of_the_person(&["reflog", "expire", "--expire=now", "--all"]);
    of_the_person(&["gc", "-q", "--prune=now"]);
    assert_eq!(of_the_person(&["cat-file", "-p", &format!("{point}:only.txt")]), "only here");
    assert_eq!(of_the_person(&["log", "--branches", "--format=%s"]), "start");
    assert_eq!(run(&p.folder(), &["diff", "--cached", "--name-only"]), "", "nothing got ready");
    forget_all(&p.folder(), "task").unwrap();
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
    assert!(!run(&p.folder(), &["ls-tree", "-r", "--name-only", &point]).contains(".env"));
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
    fs::remove_file(p.folder().join("gone.txt")).unwrap();
    let before = p.picture();
    let open = system::in_use(&p.folder().join("open/b.txt"));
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
    fs::remove_file(p.folder().join("old.txt")).unwrap();
    let way = way(&p.folder(), &p.now().tree, &point).unwrap();
    assert_eq!(
        (way.gone, way.back),
        (vec!["new.txt".into()], vec!["a.txt".into(), "old.txt".into()])
    );
}

#[test]
fn a_file_deleted_in_a_commit_and_back_again_is_told_once() {
    let p = Place::new();
    let folder = p.folder();
    let then = p.now().tree.clone();
    run(&folder, &["rm", "-q", "old.txt"]);
    run(&folder, &["commit", "-qm", "of the agent"]);
    let own = own_between(&folder, &then, &p.now().tree, None).unwrap();
    let own = Own::of(&folder, &own).unwrap();
    let told = || {
        let all = Work(&folder).changes(&own).unwrap().into_iter();
        all.map(|c| (c.path, c.added, c.removed)).collect::<Vec<_>>()
    };
    assert_eq!(told(), [("old.txt".to_owned(), 0, 1)]);
    p.write("old.txt", "old\n");
    assert_eq!(told(), [], "it is as it was");
    p.write("old.txt", "old\nand more\n");
    assert_eq!(told(), [("old.txt".to_owned(), 1, 0)]);
    let lines = Work(&folder).diff(&own.base, "old.txt").unwrap();
    let signs: String = lines.iter().map(|l| l.sign).collect();
    assert_eq!(signs, "@ +");
}

#[test]
fn a_branch_without_commits_has_points_too() {
    let p = Place::new();
    run(&p.folder(), &["checkout", "-q", "--orphan", "empty"]);
    p.write("a.txt", "first\n");
    let point = p.point("1");
    p.write("a.txt", "second\n");
    p.go(&point).unwrap();
    assert_eq!(p.read("a.txt"), "first\n");
}

#[test]
fn what_weighs_too_much_is_in_no_point() {
    let p = Place::new();
    let heavy = fs::File::create(p.folder().join("video.mp4")).unwrap();
    heavy.set_len(51 * 1024 * 1024).unwrap();
    p.write("small.txt", "small\n");
    let names = ask(&p.folder(), &["ls-tree", "-r", "--name-only", &p.now().tree]).unwrap();
    assert!(names.contains("small.txt") && !names.contains("video.mp4"), "{names}");
}

#[test]
fn if_it_fails_halfway_only_what_was_written_goes_back() {
    let p = Place::new();
    for path in ["a.txt", "open/b.txt"] {
        p.write(path, "first\n");
    }
    let point = p.point("1");
    for path in ["a.txt", "open/b.txt"] {
        p.write(path, "second\n");
    }
    let now = p.now();
    // Another agent goes on in the same folder, in a file that does not move.
    p.write("old.txt", "third\n");
    let open = system::in_use(&p.folder().join("open/b.txt"));
    assert_eq!(now.bring(&point).unwrap_err().reason, Reason::FileInUse);
    drop(open);
    let now = ["a.txt", "open/b.txt", "old.txt"].map(|path| p.read(path));
    assert_eq!(now, ["second\n", "second\n", "third\n"]);
}

#[test]
fn what_git_was_told_not_to_look_at_is_not_written_over() {
    let p = Place::new();
    let point = p.point("1");
    p.write("a.txt", "second\n");
    run(&p.folder(), &["add", "a.txt"]);
    run(&p.folder(), &["update-index", "--assume-unchanged", "a.txt"]);
    p.write("a.txt", "only here\n");
    let was = p.go(&point).unwrap();
    assert_eq!(p.read("a.txt"), "a\n");
    p.go(&was).unwrap();
    assert_eq!(p.read("a.txt"), "only here\n", "it can be recovered");
}
