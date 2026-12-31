use super::*;
use crate::{common::TestFolder, git::alone};
use std::fs;

struct Place(TestFolder);

impl Place {
    fn new(files: &[(&str, &str)]) -> Self {
        let p = Self(TestFolder::new());
        alone(&p.0, &["init", "-q", "-b", "work"]).unwrap();
        files.iter().for_each(|(path, text)| p.write(path, text));
        p
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap_or("nothing".into()).replace('\r', "")
    }
    fn tree(&self) -> String {
        Now::of(&self.0).unwrap().tree.clone()
    }
    /// The files with these changes, and the folder as it was.
    fn with(&self, files: &[(&str, Option<&str>)]) -> String {
        let was: Vec<_> = files.iter().map(|(path, _)| (*path, self.read(path))).collect();
        for (path, text) in files {
            match text {
                Some(text) => self.write(path, text),
                None => fs::remove_file(self.0.join(path)).unwrap(),
            }
        }
        let tree = self.tree();
        for (path, text) in was {
            if text == "nothing" {
                fs::remove_file(self.0.join(path)).unwrap();
            } else {
                self.write(path, &text);
            }
        }
        tree
    }
    fn says(&self, tree: &str, path: &str) -> String {
        git(&self.0, &["cat-file", "blob", &format!("{tree}:{path}")]).unwrap_or("nothing".into())
    }
}

const LINES: &str = "one\ntwo\nthree\nfour\nfive\nsix\n";

#[test]
fn what_two_did_in_other_lines_or_other_files_goes_together() {
    let p = Place::new(&[("a.txt", LINES), ("old.txt", "old\n")]);
    let from = p.tree();
    let ours = p.with(&[("a.txt", Some(&LINES.replace("two", "2")))]);
    let theirs = p.with(&[
        ("a.txt", Some(&LINES.replace("five", "5"))),
        ("new.txt", Some("new\n")),
        ("old.txt", None),
    ]);
    let Joined::Whole(tree) = join(&p.0, &from, &ours, &theirs).unwrap() else { panic!() };
    assert_eq!(p.says(&tree, "a.txt"), LINES.replace("two", "2").replace("five", "5"));
    assert_eq!(
        (p.says(&tree, "new.txt").as_str(), p.says(&tree, "old.txt").as_str()),
        ("new\n", "nothing")
    );
    assert_eq!(p.read("a.txt"), LINES, "nothing moved in the folder");
}

#[test]
fn where_two_changed_the_same_there_are_marks_until_somebody_takes_them_away() {
    let p = Place::new(&[("a.txt", LINES), ("b.txt", "b\n")]);
    let from = p.tree();
    let ours = p.with(&[("a.txt", Some(&LINES.replace("two", "of one")))]);
    let theirs = p.with(&[
        ("a.txt", Some(&LINES.replace("two", "of the other"))),
        ("b.txt", Some("Title\n=======\n")),
    ]);
    let Joined::Clash { tree, files } = join(&p.0, &from, &ours, &theirs).unwrap() else {
        panic!()
    };
    assert_eq!(files, ["a.txt"]);
    let text = p.says(&tree, "a.txt");
    assert!(text.contains("of one\n=======\nof the other\n"), "{text}");
    assert_eq!(marked(&p.0, &ours, &tree).unwrap(), ["a.txt"], "a title is not a mark");
    assert!(marked(&p.0, &tree, &tree).unwrap().is_empty(), "they were there before");
    // Half of them taken away is not all of them.
    let half: String =
        text.lines().filter(|l| !l.starts_with('<')).map(|l| format!("{l}\r\n")).collect();
    let half = p.with(&[("a.txt", Some(&half))]);
    assert_eq!(marked(&p.0, &ours, &half).unwrap(), ["a.txt"]);
    assert!(marked(&p.0, &ours, &theirs).unwrap().is_empty());
}

#[test]
fn the_marks_of_one_that_was_renamed_are_marks_too() {
    let lines: String = (1..30).map(|n| format!("{n}\n")).collect();
    let p = Place::new(&[("a.txt", &lines)]);
    let from = p.tree();
    let ours = p.with(&[("a.txt", Some(&lines.replace("15", "ours")))]);
    let renamed = lines.replace("15", "theirs");
    let theirs = p.with(&[("a.txt", None), ("b.txt", Some(&renamed))]);
    let Joined::Clash { tree, .. } = join(&p.0, &from, &ours, &theirs).unwrap() else {
        panic!("they changed the same line");
    };
    assert!(p.says(&tree, "b.txt").contains(":a.txt"), "{}", p.says(&tree, "b.txt"));
    assert_eq!(marked(&p.0, &from, &tree).unwrap(), ["b.txt"]);
}

#[test]
fn a_moment_takes_what_came_later_and_keeps_what_was_done_since() {
    let p = Place::new(&[("a.txt", LINES), ("b.txt", "b\n")]);
    let point = p.tree();
    let before = p.with(&[("a.txt", Some(&LINES.replace("one", "1"))), ("b.txt", Some("mine\n"))]);
    let after = p.with(&[
        ("a.txt", Some(&LINES.replace("one", "1").replace("six", "6"))),
        ("b.txt", Some("mine, and theirs\n")),
        ("c.txt", Some("theirs\n")),
    ]);
    let now = with_what_came(&p.0, &point, &before, &after).unwrap();
    assert_eq!(p.says(&now, "a.txt"), LINES.replace("six", "6"), "its own first line is not there");
    assert_eq!(p.says(&now, "c.txt"), "theirs\n");
    assert_eq!(p.says(&now, "b.txt"), "mine, and theirs\n", "what is of others never goes back");
}

#[test]
fn what_got_halfway_goes_back_and_what_somebody_wrote_since_stays() {
    let p = Place::new(&[("a.txt", "a\n"), ("b.txt", "b\n"), ("c.txt", "c\n")]);
    let before = p.tree();
    let after = p.with(&[
        ("a.txt", Some("came\n")),
        ("b.txt", Some("came\n")),
        ("c.txt", Some("came\n")),
        ("new.txt", Some("came\n")),
    ]);
    // Lacrax closed with two of them written, and the person went on with another.
    p.write("a.txt", "came\n");
    p.write("new.txt", "came\n");
    p.write("c.txt", "of the person\n");
    take_back(&p.0, &before, &after).unwrap();
    assert_eq!((p.read("a.txt").as_str(), p.read("b.txt").as_str()), ("a\n", "b\n"));
    assert_eq!(
        (p.read("c.txt").as_str(), p.read("new.txt").as_str()),
        ("of the person\n", "nothing")
    );
}

#[test]
fn a_name_in_capitals_does_not_take_the_place_of_another() {
    let p = Place::new(&[("Cart.txt", "of the folder\n")]);
    let now = p.tree();
    alone(&p.0, &["config", "core.ignorecase", "true"]).unwrap();
    let blob = alone(&p.0, &["rev-parse", &format!("{now}:Cart.txt")]).unwrap();
    let tree = |names: &[&str]| {
        let lines: String = names.iter().map(|n| format!("100644 blob {blob}\t{n}\n")).collect();
        let mut c = crate::git::plain(&p.0);
        c.arg("mktree");
        String::from_utf8(crate::git::tell(c, &lines).unwrap().stdout).unwrap().trim().to_owned()
    };
    let of = |names: &[&str]| same_but_for_capitals(&p.0, &now, &tree(names)).unwrap();
    assert_eq!(of(&["Cart.txt", "cart.txt"]).as_deref(), Some("cart.txt"));
    assert_eq!(of(&["Cart.txt", "other.txt"]), None);
    assert_eq!(of(&["cart.txt"]), None, "it only changed its name");
}
