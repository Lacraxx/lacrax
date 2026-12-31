use super::*;
use crate::{
    common::TestFolder,
    git::{Now, current_branch, is_worktree, keep, keys_in, root},
};
use std::{
    thread::sleep,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// A folder of the person with no git, and where Lacrax has the one that it makes.
fn place() -> (TestFolder, PathBuf, PathBuf) {
    let all = TestFolder::new();
    let (folder, at) = (all.join("letters"), all.join("home/git/1"));
    fs::create_dir_all(folder.join("node_modules/x")).unwrap();
    for (path, text) in [
        ("unix.txt", "one\ntwo\n"),
        ("windows.txt", "one\r\ntwo\r\n"),
        (".env", "KEY=1\n"),
        (".env.example", "KEY=\n"),
        ("node_modules/x/i.js", "x"),
    ] {
        fs::write(folder.join(path), text).unwrap();
    }
    (all, folder, at)
}

fn names(folder: &Path, tree: &str) -> String {
    git(folder, &["ls-tree", "-r", "--name-only", tree]).unwrap().replace('\n', " ")
}

#[test]
fn a_folder_without_git_goes_back_byte_by_byte_and_nothing_is_left_in_it() {
    let (_all, folder, at) = place();
    assert_eq!(get_ready(&folder, &at), Ok(false));
    let point = Now::of(&folder).unwrap().tree.clone();
    assert_eq!(names(&folder, &point), ".env.example unix.txt windows.txt ");
    keep(&folder, ["task", "turn"], &point).unwrap();
    for path in ["unix.txt", "windows.txt", "new.txt"] {
        fs::write(folder.join(path), "other\n").unwrap();
    }
    // Lacrax closed and opened in between: it is the same one.
    know(&folder, None);
    assert_eq!(get_ready(&folder, &at), Ok(false));
    Now::of(&folder).unwrap().go_to(&point).unwrap();
    let read = |path: &str| fs::read_to_string(folder.join(path)).unwrap_or_default();
    assert_eq!((read("unix.txt").as_str(), read("new.txt").as_str()), ("one\ntwo\n", ""));
    assert_eq!(read("windows.txt"), "one\r\ntwo\r\n");
    assert!(!folder.join(".git").exists() && folder.join("node_modules/x/i.js").exists());
    assert!(is_worktree(&folder) && current_branch(&folder).is_none());
    assert_eq!(keys_in(&folder).unwrap(), [".env"]);
}

#[test]
fn what_is_known_of_each_file_is_there_the_next_time() {
    let (_all, folder, at) = place();
    get_ready(&folder, &at).unwrap();
    Now::of(&folder).unwrap();
    let known = git(&folder, &["ls-files"]).unwrap();
    assert!(known.contains("unix.txt"), "it would read all of them again: {known}");
}

#[test]
fn a_change_in_the_same_second_as_the_last_look_is_seen() {
    let second = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    for has_git in [false, true] {
        let (_all, folder, at) = place();
        if has_git {
            alone(&folder, &["init", "-q"]).unwrap();
        }
        get_ready(&folder, &at).unwrap();
        // Both as long. A computer that never does it all in one second proves nothing here.
        for _ in 0..20 {
            let began = second();
            fs::write(folder.join("unix.txt"), "old").unwrap();
            if has_git {
                git(&folder, &["add", "unix.txt"]).unwrap();
            } else {
                Now::of(&folder).unwrap();
            }
            fs::write(folder.join("unix.txt"), "new").unwrap();
            if second() == began {
                break;
            }
        }
        sleep(Duration::from_millis(1100));
        let tree = Now::of(&folder).unwrap().tree.clone();
        let kept = git(&folder, &["show", &format!("{tree}:unix.txt")]);
        assert_eq!(kept.as_deref(), Ok("new"), "with its own git: {has_git}");
    }
}

#[test]
fn when_the_person_begins_to_use_git_its_points_go_there() {
    let (_all, folder, at) = place();
    get_ready(&folder, &at).unwrap();
    let point = Now::of(&folder).unwrap().tree.clone();
    keep(&folder, ["task", "turn"], &point).unwrap();
    alone(&folder, &["init", "-q", "-b", "main"]).unwrap();
    assert_eq!(get_ready(&folder, &at), Ok(true), "the one apart is not needed any more");
    fs::remove_dir_all(&at).unwrap();
    assert_eq!(current_branch(&folder).as_deref(), Some("main"));
    assert_eq!(names(&folder, &point), ".env.example unix.txt windows.txt ");
    assert_eq!(get_ready(&folder, &at), Ok(false));
}

#[test]
fn what_nobody_can_go_back_to_does_not_stay_for_ever() {
    let (_all, folder, at) = place();
    get_ready(&folder, &at).unwrap();
    let write = |name: String| {
        fs::write(folder.join("unix.txt"), &name).unwrap();
        let tree = Now::of(&folder).unwrap().tree.clone();
        keep(&folder, ["task", &name], &tree).unwrap();
        tree
    };
    let (gone, kept) = (write("gone".into()), write("kept".into()));
    crate::git::forget(&folder, ["task", "gone"]).unwrap();
    // As if a long time had gone by, and a lot had been done.
    let now = ["-c", "gc.pruneExpire=now", "gc", "--quiet"];
    git(&folder, &now).unwrap();
    let is_there = |tree: &str| git(&folder, &["cat-file", "-e", tree]).is_ok();
    assert_eq!((is_there(&gone), is_there(&kept)), (false, true));
    assert_eq!(tidy(&folder), Ok(()));
    assert_eq!(names(&folder, &kept), ".env.example unix.txt windows.txt ");
}

#[test]
fn in_a_folder_with_too_much_only_the_largest_stay_out() {
    assert_eq!(up_to(vec![5, 1, 3], 100), u64::MAX);
    assert_eq!(up_to(vec![5, 1, 3], 8), 4);
    assert_eq!(up_to(vec![5, 5, 1], 7), 4, "all those of one size are treated the same");
    let (_all, folder, at) = place();
    get_ready(&folder, &at).unwrap();
    fs::write(at.join(LARGEST), "9").unwrap();
    know(&folder, None);
    get_ready(&folder, &at).unwrap();
    let tree = Now::of(&folder).unwrap().tree.clone();
    assert_eq!(names(&folder, &tree), ".env.example unix.txt ");
}

#[test]
fn everything_of_the_person_is_not_a_project() {
    let home = Path::new(if cfg!(windows) { "C:/Users/ana" } else { "/home/ana" });
    let wide = |path: PathBuf| is_wide(&path, Some(home));
    for path in ["", "Desktop", "Documents", "Downloads", "OneDrive", "OneDrive/Escritorio"] {
        assert!(wide(home.join(path)), "{path}");
    }
    assert!(wide(home.parent().unwrap().into()) && wide(home.ancestors().last().unwrap().into()));
    for path in ["Desktop/shop", "shop", "OneDrive/shop", "work/Documents"] {
        assert!(!wide(home.join(path)), "{path}");
    }
}

#[test]
fn the_folder_of_a_project_is_the_whole_repository_or_the_one_chosen() {
    let all = TestFolder::new();
    let (shop, letters) = (all.join("shop"), all.join("letters"));
    fs::create_dir_all(shop.join("src")).unwrap();
    fs::create_dir_all(&letters).unwrap();
    alone(&shop, &["init", "-q"]).unwrap();
    let same =
        |a: &str, b: &Path| Path::new(a).canonicalize().unwrap() == b.canonicalize().unwrap();
    // Also with no commits yet.
    assert!(same(&root(&shop.join("src")).unwrap(), &shop));
    let own = root(&letters).unwrap();
    assert!(same(&own, &letters) && !own.contains('\\'), "{own}");
    // One that is broken is as if there were none.
    fs::create_dir_all(letters.join(".git")).unwrap();
    assert!(same(&root(&letters).unwrap(), &letters));
    assert_eq!(get_ready(&letters, &all.join("home/git/2")), Ok(false));
    assert!(Now::of(&letters).is_ok());
    let gone = all.join("gone");
    assert_eq!(root(&gone).unwrap_err().reason, Reason::FolderGone);
    assert_eq!(get_ready(&gone, &all.join("3")).unwrap_err().reason, Reason::FolderGone);
}
