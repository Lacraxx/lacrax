//! The copy of a task: what it brings, how its work is saved, and taking it to the person.

use super::*;

#[test]
fn a_copy_brings_the_env_files_and_nothing_else_that_git_ignores() {
    let m = bench();
    let ignored = [
        (".env", "KEY=1"),
        ("web/.env.local", "KEY=2"),
        ("node_modules/a/.env", "KEY=3"),
        ("debug.log", "x"),
    ];
    let committed = [(".gitignore", ".env*\nnode_modules\n*.log\n"), ("web/page.ts", "")];
    fill(&m.dir.join("shop"), &committed, &ignored);
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    let copy = Path::new(&t.folder);
    assert_eq!(fs::read_to_string(copy.join(".env")).unwrap(), "KEY=1");
    assert_eq!(fs::read_to_string(copy.join("web/.env.local")).unwrap(), "KEY=2");
    assert!(!copy.join("node_modules").exists() && !copy.join("debug.log").exists());
    // Nor does it look like something the agent did.
    let changed: Vec<_> =
        Work::Copy(copy).changes(&t.base).unwrap().into_iter().map(|c| c.path).collect();
    assert_eq!(changed, ["README.md", "new.txt"]);
}

#[test]
fn an_env_file_that_the_copy_would_commit_stays_out_of_it() {
    let m = bench();
    // The person ignores it, but has not committed that yet: in the copy, git would take it.
    let left = [(".gitignore", ".env\n"), (".env", "KEY=1")];
    fill(&m.dir.join("shop"), &[("page.ts", "")], &left);
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    assert!(!Path::new(&t.folder).join(".env").exists());
}

#[test]
fn without_an_env_file_that_cannot_be_read_there_is_no_task_nor_half_a_copy() {
    let m = bench();
    let repo = m.dir.join("shop");
    fill(&repo, &[(".gitignore", ".env\n")], &[(".env", "KEY=1")]);
    let taken = unreadable(&repo.join(".env"));
    let prompt = || Prompt { text: "fix it".into(), ..Default::default() };
    let e = m.engine.create(&m.project, prompt()).unwrap_err();
    assert!(e.reason == Reason::WorktreeFailed && e.detail.starts_with(".env: "), "{e:?}");
    assert!(m.engine.db().tasks().unwrap().is_empty());
    drop(taken);
    // The name is free again: nothing of the first try was left.
    assert_eq!(m.engine.create(&m.project, prompt()).unwrap().branch, "lacrax/fix-it");
}

#[test]
fn a_task_with_a_mode_that_nobody_knows_leaves_no_copy_behind() {
    let m = bench();
    let prompt = |permissions: &str| Prompt {
        text: "fix it".into(),
        permissions: permissions.into(),
        ..Default::default()
    };
    let e = m.engine.create(&m.project, prompt("bypassPermissions")).unwrap_err();
    assert_eq!(e.reason, Reason::PermissionMode);
    // The name is free: nothing of that try was left.
    let t = m.engine.create(&m.project, prompt("")).unwrap();
    assert_eq!(t.branch, "lacrax/fix-it");
    // Nor does one that was closed get its copy back.
    m.wait_for(&t.id, Status::Review);
    m.engine.close(&t.id, true).unwrap();
    m.engine.release_copies();
    let e = m.engine.send(&t.id, prompt("bypassPermissions")).unwrap_err();
    assert_eq!(e.reason, Reason::PermissionMode);
    assert!(!Path::new(&t.folder).exists());
}

/// Everything the window shows of the work of a task.
fn shown(m: &Bench, id: &str) -> impl PartialEq + std::fmt::Debug + use<> {
    let shown = m.engine.work(id, |work, base| {
        let changes = work.named_changes(base)?;
        let mut diffs = Vec::new();
        for c in &changes {
            let lines = work.diff(base, &c.path)?;
            // The first separator is not drawn.
            diffs.push(lines.into_iter().skip_while(|l| l.sign == '@').collect::<Vec<_>>());
        }
        Ok((changes, diffs, work.files()?, work.read("new.txt")?.lines().count()))
    });
    shown.unwrap()
}

#[test]
fn a_closed_task_leaves_its_work_in_its_branch_and_takes_no_place() {
    let m = bench();
    let repo = m.dir.join("shop");
    fill(&repo, &[(".gitignore", "node_modules\n")], &[]);
    // What would stop or hang a commit of the person: a hook, a signature and no name.
    write_hook(&repo.join(".git/hooks/pre-commit"), "#!/bin/sh\nexit 1\n");
    for (key, value) in [("commit.gpgsign", "true"), ("user.name", ""), ("user.email", "")] {
        git_in(&repo, &["config", key, value]);
    }
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    // A link that goes out of the copy, as those of a package that is being developed.
    let (outside, modules) = (m.dir.join("library"), Path::new(&t.folder).join("node_modules"));
    for folder in [&outside, &modules] {
        fs::create_dir(folder).unwrap();
    }
    fs::write(outside.join("theirs.txt"), "theirs").unwrap();
    link_folder(&modules.join("library"), &outside);
    let before = shown(&m, &t.id);
    m.engine.close(&t.id, true).unwrap();
    // As if Lacrax had closed right after saving: the next one ends the job.
    let next = open_engine(&m.dir, &m.events);
    assert!(Path::new(&t.folder).exists());
    next.release_copies();
    assert!(!Path::new(&t.folder).exists());
    assert_eq!(fs::read_dir(m.dir.join("home/gone")).unwrap().count(), 0);
    assert!(outside.join("theirs.txt").exists(), "deleting the copy went through a link");
    assert_eq!(shown(&m, &t.id), before);
    assert_eq!(git_says(&repo, &["log", "--format=%s", "lacrax/fix-it"]), "fix it\nmore\nstart");
    assert_eq!(git_says(&repo, &["worktree", "list"]).lines().count(), 1);
    // The person's folder is where it was.
    assert_eq!(git_says(&repo, &["log", "--format=%s"]), "more\nstart");
    assert_eq!(git_says(&repo, &["status", "--porcelain"]), "");
}

#[test]
fn a_closed_task_goes_on_where_it_was_with_the_env_files_of_today() {
    let m = bench();
    let repo = m.dir.join("shop");
    fill(&repo, &[(".gitignore", ".env\n")], &[(".env", "KEY=1")]);
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    m.engine.close(&t.id, false).unwrap();
    m.engine.release_copies();
    assert!(!Path::new(&t.folder).exists());
    fs::write(repo.join(".env"), "KEY=2").unwrap();
    // An editor that had a file open saves it, and makes the folder again: that is no copy.
    fs::create_dir(&t.folder).unwrap();
    fs::write(Path::new(&t.folder).join("late.txt"), "late").unwrap();
    assert!(m.engine.work(&t.id, |work, _| work.read("new.txt")).is_ok());
    let go_on = || Prompt { text: "go on".into(), ..Default::default() };
    assert_eq!(m.engine.send(&t.id, go_on()).unwrap_err().reason, Reason::WorktreeFailed);
    fs::remove_dir_all(&t.folder).unwrap();
    m.engine.send(&t.id, Prompt { text: "permission echo".into(), ..Default::default() }).unwrap();
    let again = m.wait_for(&t.id, Status::Permission);
    assert_eq!((&again.folder, &again.session), (&t.folder, &t.session));
    let copy = Path::new(&t.folder);
    assert_eq!(fs::read_to_string(copy.join(".env")).unwrap(), "KEY=2");
    assert_eq!(fs::read_to_string(copy.join("new.txt")).unwrap().lines().count(), 2);
    // Working again, nobody takes its copy away.
    m.engine.release_copies();
    assert!(copy.join("new.txt").exists());
}

#[test]
fn a_copy_that_something_has_open_stays_whole_until_it_is_free() {
    let m = bench();
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    let copy = Path::new(&t.folder);
    // Where a copy moves with its files open, what stops it is the folder it is in.
    let open = in_use(&if cfg!(windows) { copy.join("new.txt") } else { copy.into() });
    m.engine.close(&t.id, true).unwrap();
    // What the person writes there meanwhile is not lost either.
    fs::write(copy.join("late.txt"), "late").unwrap();
    m.engine.release_copies();
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Done);
    assert!(copy.join("README.md").exists() && copy.join(".git").exists());
    let trouble = |e: &Event| matches!(e, Event::Trouble(_));
    assert!(!m.events.lock().unwrap().iter().any(trouble), "it is nothing the person must solve");
    drop(open);
    m.engine.release_copies();
    assert!(!copy.exists());
    assert_eq!(m.engine.work(&t.id, |work, _| work.read("late.txt")).unwrap(), "late");
}

#[test]
fn a_task_whose_work_cannot_be_saved_stays_open_and_keeps_it() {
    let m = bench();
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    let file = Path::new(&t.folder).join("new.txt");
    let taken = unreadable(&file);
    let e = m.engine.close(&t.id, true).unwrap_err();
    assert!(e.reason == Reason::WorkNotSaved && e.detail.contains("new.txt"), "{e:?}");
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Review);
    drop(taken);
    m.engine.release_copies();
    assert!(file.exists(), "it is still open: its copy is not to be touched");
}

#[test]
fn a_copy_that_git_could_not_give_back_is_never_deleted() {
    let m = bench();
    let (a, b) = (m.create("fix it"), m.create("fix that"));
    let (a, b) = (m.wait_for(&a.id, Status::Review), m.wait_for(&b.id, Status::Review));
    // Another repository inside, as when the agent brings a library to read it.
    let library = Path::new(&a.folder).join("library");
    fs::create_dir(&library).unwrap();
    git_in(&library, &["init", "-q"]);
    git_in(&library, &["commit", "-q", "--allow-empty", "-m", "theirs"]);
    m.engine.close(&a.id, true).unwrap();
    m.engine.release_copies();
    assert!(library.exists());
    // The person moved the project: the copy no longer belongs to anything.
    fs::rename(m.dir.join("shop"), m.dir.join("moved")).unwrap();
    m.engine.close(&b.id, true).unwrap();
    m.engine.release_copies();
    assert_eq!(m.engine.db().task(&b.id).unwrap().status, Status::Done);
    assert!(Path::new(&b.folder).join("new.txt").exists());
}

#[test]
fn without_its_branch_a_closed_task_says_so_and_no_other_takes_its_place() {
    let m = bench();
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    m.engine.close(&t.id, true).unwrap();
    m.engine.release_copies();
    // The person merged it and deleted it.
    git_in(&m.dir.join("shop"), &["branch", "-D", &t.branch]);
    let gone = Reason::BranchMissing.with(&t.branch);
    assert_eq!(m.engine.work(&t.id, |work, base| work.changes(base)).unwrap_err(), gone);
    let more = Prompt { text: "go on".into(), ..Default::default() };
    assert_eq!(m.engine.send(&t.id, more).unwrap_err(), gone);
    assert_eq!(m.engine.db().task(&t.id).unwrap().status, Status::Done);
    // With its folder, the old one would show and delete the work of the new one.
    let new = m.create("fix it");
    assert_ne!(new.folder, t.folder);
}

#[test]
fn the_work_of_a_closed_task_goes_to_the_folder_of_the_person_only_when_they_say() {
    let m = bench();
    let repo = m.dir.join("shop");
    let into = git_says(&repo, &["symbolic-ref", "--short", "HEAD"]);
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    assert_eq!(t.started_from, into);
    // Its last work is only in the copy, and would be left behind.
    assert_eq!(m.engine.merge(&t.id, &into).unwrap_err().reason, Reason::TaskOpen);
    m.engine.close(&t.id, true).unwrap();
    let check = m.engine.check_merge(&t.id).unwrap();
    assert_eq!((check.fit, check.into.as_str()), (Fit::Ready, into.as_str()));
    assert_eq!(git_says(&repo, &["status", "--porcelain"]), "", "looking touched the folder");

    m.engine.merge(&t.id, &into).unwrap();
    assert_eq!(git_says(&repo, &["status", "--porcelain"]), "M  README.md\nA  new.txt");
    let merged = |m: &Bench| m.engine.db().task(&t.id).unwrap().merged_into;
    assert_eq!(merged(&m), into);
    // The person thinks better of it.
    git_in(&repo, &["reset", "-q", "--hard"]);
    assert_eq!(m.engine.check_merge(&t.id).unwrap().fit, Fit::Ready);
    assert_eq!(merged(&m), "");
    // Merged by the person, on their own.
    git_in(&repo, &["merge", "-q", "--squash", &t.branch]);
    git_in(&repo, &["commit", "-qm", "mine"]);
    assert_eq!(m.engine.check_merge(&t.id).unwrap().fit, Fit::Merged);
    assert_eq!(merged(&m), into);
    // Working again, what it does now is not there.
    m.engine.send(&t.id, Prompt { text: "go on".into(), ..Default::default() }).unwrap();
    assert_eq!(merged(&m), "");
    m.wait_for(&t.id, Status::Review);
}

#[test]
fn discarding_takes_the_copy_and_the_branch_and_leaves_what_was_said() {
    let m = bench();
    let repo = m.dir.join("shop");
    let why = |r: Res<()>| r.err().map(|e| e.reason);
    let t = m.create("slow");
    m.engine.tick();
    assert_eq!(why(m.engine.discard(&t.id)), Some(Reason::TaskOpen), "its agent works");
    m.engine.stop(&t.id).unwrap();

    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    m.engine.discard(&t.id).unwrap();
    // As if Lacrax had closed right there: the next one takes the copy away.
    let next = open_engine(&m.dir, &m.events);
    next.release_copies();
    assert!(!Path::new(&t.folder).exists());
    assert_eq!(git_says(&repo, &["branch", "--list", &t.branch]), "");
    assert_eq!(git_says(&repo, &["status", "--porcelain"]), "");
    let after = next.db().task(&t.id).unwrap();
    assert!(after.discarded && after.status == Status::Cancelled && after.added == 0);
    assert_eq!(next.conversation(&t.id).unwrap()[0].text, "fix it");
    let more = Prompt { text: "go on".into(), ..Default::default() };
    assert_eq!(why(next.send(&t.id, more)), Some(Reason::WorkDiscarded));
    assert_eq!(why(next.work(&t.id, |w, _| w.files().map(drop))), Some(Reason::WorkDiscarded));

    // With its copy gone long ago, and with its branch open in the folder of the person.
    let t = m.wait_for(&m.create("another").id, Status::Review);
    m.engine.close(&t.id, true).unwrap();
    m.engine.release_copies();
    git_in(&repo, &["switch", "-q", &t.branch]);
    assert_eq!(why(m.engine.discard(&t.id)), Some(Reason::BranchInUse));
    assert!(!m.engine.db().task(&t.id).unwrap().discarded);
    git_in(&repo, &["switch", "-q", "-"]);
    m.engine.discard(&t.id).unwrap();
    assert_eq!(git_says(&repo, &["branch", "--list", &t.branch]), "");
}

#[test]
fn a_correction_after_merging_is_no_clash_and_discarding_counts_all_that_is_there() {
    let m = bench();
    let repo = m.dir.join("shop");
    let into = git_says(&repo, &["symbolic-ref", "--short", "HEAD"]);
    let t = m.wait_for(&m.create("fix it").id, Status::Review);
    // The person goes on in the copy, with something that is not text too.
    fs::write(Path::new(&t.folder).join("mine.txt"), "1\n2\n3\n").unwrap();
    fs::write(Path::new(&t.folder).join("logo.png"), b"\x89PNG\0\0").unwrap();
    let loss = m.engine.loss(&t.id).unwrap();
    assert_eq!((loss.files, loss.added), (4, t.added + 3));
    assert_eq!(loss.kept_in, "");
    m.engine.close(&t.id, true).unwrap();
    m.engine.merge(&t.id, &into).unwrap();
    assert_eq!(m.engine.loss(&t.id).unwrap().kept_in, into);
    fs::write(repo.join("new.txt"), "corrected\n").unwrap();
    git_in(&repo, &["commit", "-qam", "mine"]);
    assert_eq!(m.engine.check_merge(&t.id).unwrap().fit, Fit::Merged);
    // It is no longer all there, so nobody promises it.
    assert_eq!(m.engine.loss(&t.id).unwrap().kept_in, "");
}
