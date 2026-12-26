use super::*;
use crate::common::{TestFolder, system::write_hook};
use std::{fs, path::PathBuf};

/// A repo of the person whose GitHub is a folder next to it.
struct Place(TestFolder);

impl Place {
    fn new() -> Self {
        let p = Self(TestFolder::new());
        for folder in [p.repo(), p.github()] {
            fs::create_dir_all(folder).unwrap();
        }
        run(&p.github(), &["init", "-q", "--bare"]);
        run(&p.repo(), &["init", "-q", "-b", "develop"]);
        p.run(&["remote", "add", "origin", "git@github.com:ana/shop.git"]);
        let instead = format!("url.{}.pushInsteadOf", p.github().to_string_lossy());
        p.run(&["config", &instead, "https://github.com/ana/shop.git"]);
        p.commit("a.txt", "one\n");
        p
    }
    fn repo(&self) -> PathBuf {
        self.0.join("shop")
    }
    fn github(&self) -> PathBuf {
        self.0.join("github")
    }
    fn run(&self, args: &[&str]) -> String {
        run(&self.repo(), args)
    }
    fn commit(&self, path: &str, text: &str) -> String {
        fs::write(self.repo().join(path), text).unwrap();
        self.run(&["add", "--force", path]);
        self.run(&["commit", "-qm", path]);
        self.run(&["rev-parse", "HEAD"])
    }
    fn push(&self, commit: &str) -> Res<()> {
        push(&self.repo(), Path::new("no-gh"), "ana/shop", commit, "lacrax/x")
    }
    fn uploaded(&self) -> String {
        run(&self.github(), &["for-each-ref", "--format=%(refname) %(objectname)"])
    }
    fn hook(&self, folder: &str, text: &str) {
        fs::create_dir_all(self.repo().join(folder)).unwrap();
        write_hook(&self.repo().join(folder).join("pre-push"), text);
    }
}

fn run(folder: &Path, args: &[&str]) -> String {
    let own = "-c user.name=p -c user.email=p@example.invalid -c commit.gpgsign=false -c tag.gpgsign=false";
    let own: Vec<_> = own.split(' ').collect();
    git(folder, &[&own, args].concat()).unwrap().trim().to_owned()
}

#[test]
fn a_repository_is_on_github_only_when_github_is_its_host() {
    for url in [
        "https://github.com/ana/shop.git",
        "https://ana@GitHub.com/ana/shop",
        "git@github.com:ana/shop.git",
        "ssh://git@github.com/ana/shop.git/",
    ] {
        assert_eq!(on_github(url).as_deref(), Some("ana/shop"), "{url}");
    }
    for url in [
        "https://gitlab.com/ana/shop.git",
        "https://github.com.example.com/ana/shop.git",
        "https://notgithub.com/ana/shop.git",
        "https://github.com/ana",
        "https://github.com/ana/shop/tree",
        "https://github.com/ana/shop?x=$(rm)",
        "C:/repos/github.com",
        "",
    ] {
        assert_eq!(on_github(url), None, "{url}");
    }
}

#[test]
fn it_goes_to_the_remote_that_the_branch_follows() {
    let p = Place::new();
    let repo = |branch: &str| github_remote(&p.repo(), branch).map(|r| r.repo);
    assert_eq!(repo("develop").as_deref(), Some("ana/shop"));
    p.run(&["remote", "add", "team", "https://github.com/team/shop.git"]);
    p.run(&["config", "branch.develop.remote", "team"]);
    assert_eq!(repo("develop").as_deref(), Some("team/shop"));
    assert_eq!(repo("").as_deref(), Some("ana/shop"));
    // One that only follows another branch of this same folder.
    p.run(&["config", "branch.develop.remote", "."]);
    assert_eq!(repo("develop").as_deref(), Some("ana/shop"));
    p.run(&["remote", "set-url", "origin", "https://gitlab.com/ana/shop.git"]);
    assert_eq!(repo("develop"), None);
}

#[test]
fn only_that_commit_is_uploaded_whatever_the_person_has_configured() {
    let p = Place::new();
    let ran = p.0.join("ran").to_string_lossy().replace('\\', "/");
    p.hook(".git/hooks", &format!("#!/bin/sh\necho ran > '{ran}'\n"));
    p.run(&["config", "push.followTags", "true"]);
    p.run(&["config", "push.gpgSign", "true"]);
    p.run(&["tag", "-a", "v1", "-m", "of the person"]);
    let first = p.run(&["rev-parse", "HEAD"]);
    p.push(&first).unwrap();
    assert_eq!(p.uploaded(), format!("refs/heads/lacrax/x {first}"));
    assert!(!p.0.join("ran").exists(), "it ran a hook");
    // Again with nothing new, as when Lacrax closed right after uploading it.
    p.push(&first).unwrap();
    let second = p.commit("b.txt", "two\n");
    p.push(&second).unwrap();
    assert_eq!(p.uploaded(), format!("refs/heads/lacrax/x {second}"));
}

#[test]
fn no_rule_of_the_configuration_takes_it_to_another_address() {
    let p = Place::new();
    let url = "https://github.com/ana/other.git";
    p.run(&["remote", "set-url", "origin", url]);
    p.run(&["config", "url.git@github.com:.insteadOf", "https://github.com/"]);
    p.run(&["config", "url.https://example.com/.pushInsteadOf", "https://github.com/"]);
    let [fetch, push] = exactly(url);
    for which in [&["remote", "get-url", "origin"][..], &["remote", "get-url", "--push", "origin"]]
    {
        assert_ne!(p.run(which), url, "the rules do nothing");
        assert_eq!(p.run(&[&["-c", &fetch, "-c", &push], which].concat()), url);
    }
}

#[test]
fn what_somebody_else_uploaded_is_never_written_over() {
    let p = Place::new();
    let start = p.run(&["rev-parse", "HEAD"]);
    let theirs = p.commit("theirs.txt", "theirs\n");
    p.push(&theirs).unwrap();
    p.run(&["reset", "-q", "--hard", &start]);
    let ours = p.commit("ours.txt", "ours\n");
    let e = p.push(&ours).unwrap_err();
    assert_eq!((e.reason, e.detail.as_str()), (Reason::BranchTaken, "lacrax/x"));
    assert_eq!(p.uploaded(), format!("refs/heads/lacrax/x {theirs}"));
}

#[test]
fn why_github_refuses_reaches_the_person() {
    let p = Place::new();
    let start = p.run(&["rev-parse", "HEAD"]);
    let refuse = "#!/bin/sh\necho 'GH013: it holds a secret' >&2\nexit 1\n";
    write_hook(&p.github().join("hooks/pre-receive"), refuse);
    let e = p.push(&start).unwrap_err();
    assert_eq!((e.reason, e.detail.as_str()), (Reason::PushFailed, "GH013: it holds a secret"));
    assert_eq!(p.uploaded(), "");
    assert_eq!(what_it_said("fatal: no network\n"), "fatal: no network");
}

#[test]
fn the_commits_of_the_person_that_nobody_has_seen_are_counted() {
    let p = Place::new();
    let start = p.run(&["rev-parse", "HEAD"]);
    let count = |commit: &str| commits_missing(&p.repo(), "origin", commit).unwrap();
    assert_eq!(count(&start), 1);
    p.run(&["update-ref", "refs/remotes/origin/develop", &start]);
    assert_eq!(count(&start), 0);
    let last = p.commit("b.txt", "two\n");
    // On another server of theirs, which is not where it goes.
    p.run(&["update-ref", "refs/remotes/internal/develop", &last]);
    assert_eq!(count(&last), 1);
}

#[test]
fn the_keys_of_the_person_are_seen_in_any_commit_even_if_a_later_one_deletes_them() {
    let p = Place::new();
    let start = p.commit(".gitignore", ".env*\n!.env.example\n");
    p.run(&["update-ref", "refs/remotes/origin/develop", &start]);
    let keys = |commit: &str| keys_to_upload(&p.repo(), "origin", commit).unwrap();
    let clean = p.commit(".env.example", "KEY=\n");
    assert!(keys(&clean).is_empty());
    // Tracked in their folder: it is of the project, whatever .gitignore says.
    p.run(&["switch", "-qc", "lacrax/x"]);
    fs::create_dir(p.repo().join("web")).unwrap();
    p.commit("web/.env.local", "KEY=1\n");
    p.run(&["rm", "-q", "web/.env.local"]);
    p.run(&["commit", "-qm", "no longer"]);
    let tip = p.run(&["rev-parse", "HEAD"]);
    p.run(&["update-ref", "refs/remotes/internal/x", &tip]);
    assert_eq!(keys(&tip), ["web/.env.local"]);
    // Already on GitHub: it is late to stop it.
    p.run(&["update-ref", "refs/remotes/origin/x", &tip]);
    assert!(keys(&tip).is_empty());
}

#[test]
fn a_hook_that_will_not_run_is_noticed_wherever_it_is() {
    let p = Place::new();
    let has = || has_push_hook(&p.repo());
    assert!(!has());
    p.hook(".git/hooks", "#!/bin/sh\n");
    assert!(has());
    p.run(&["config", "core.hooksPath", ".husky/_"]);
    p.hook(".husky/_", "#!/bin/sh\n");
    assert!(!has(), "that one is of Husky, and the project has none");
    p.hook(".husky", "pnpm test\n");
    assert!(has());
}
