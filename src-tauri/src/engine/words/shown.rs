//! What it is shown of a task to write those words. Never the keys of the person.

use super::WordsFor;
use crate::{
    ai::{Message, MessageKind},
    common::{Reason, Res, truncate_text},
    db::{StepState, Task},
    engine::{
        Engine,
        agents::quoted,
        checks::{is_itself, read_in},
        turns::first_line,
    },
    git::{self, Work},
};
use std::path::Path;

/// In letters. All that it is shown is paid for.
const ENOUGH: usize = 24_000;
const ENOUGH_OF_ONE: usize = 4_000;
const MOST_FILES: usize = 60;

/// Where a project says how its commits and its pull requests are written.
const TOLD: [&str; 3] = ["AGENTS.md", "CLAUDE.md", "CONTRIBUTING.md"];

const ONE_LANGUAGE: &str = "\nWrite it in the language of the last commits above, although what was said in the task is in another one.\n";
const IN_ITS_LANGUAGE: &str = "\nWrite the title and all of the text in the language of the last commits above, although what was said in the task is in another one.\n";
const UNCHECKED: &str = "There are no results of checks. So the text says nothing of tests or checks, not even that there are none or that nobody ran them.\n";

pub(super) struct Shown {
    pub(super) rules: &'static str,
    pub(super) words: String,
}

/// The parts that say something of that. The rest of what an agent is told does not matter here.
fn about_commits(text: &str) -> String {
    let is_word = |c: char| !c.is_alphanumeric();
    let says = |part: &&str| {
        let has = |word: &str| part.split(is_word).any(|w| w.eq_ignore_ascii_case(word));
        ["commit", "commits", "PR", "PRs", "pull"].iter().any(|word| has(word))
    };
    let text = text.replace("\r\n", "\n");
    truncate_text(&text.split("\n\n").filter(says).collect::<Vec<_>>().join("\n\n"), ENOUGH_OF_ONE)
}

/// Of what the person put aside, what its agent did and what it said at the end.
fn attempt(messages: &[Message]) -> String {
    let done = |m: &&Message| m.kind == MessageKind::Action && m.denied.is_none();
    let told = |m: &Message| {
        let verb = m.verb.map(|v| format!("{v:?}")).unwrap_or_default().to_lowercase();
        format!("- {verb}: {}\n", first_line(&m.text, 300))
    };
    let all: String = messages.iter().filter(done).map(told).collect();
    let of = |kind: MessageKind| messages.iter().filter(move |m| m.kind == kind);
    let asked: Vec<_> = of(MessageKind::User).map(|m| m.text.as_str()).collect();
    let end = of(MessageKind::Text).next_back().map(|m| m.text.as_str()).unwrap_or_default();
    quoted("what the person asked for", &truncate_text(&asked.join("\n\n"), ENOUGH_OF_ONE))
        + &quoted("what its agent did", &truncate_text(&all, ENOUGH_OF_ONE * 2))
        + &quoted("what its agent said at the end", &truncate_text(end, ENOUGH_OF_ONE))
}

impl Engine {
    pub(super) fn shown_for(&self, id: &str, what: WordsFor, language: &str) -> Res<Shown> {
        if what == WordsFor::Avoid {
            // Only of the last thing that happened: with something asked for since, it is late.
            let aside = self.conversation(id)?.pop().and_then(|m| m.aside);
            let aside = aside.ok_or(Reason::RequestGone)?;
            let words = attempt(&aside.messages) + &format!("\nWrite in {language}.\n");
            return Ok(Shown { rules: include_str!("avoid.md"), words });
        }
        let t = self.mergeable(id)?;
        let repo = self.repo_of(&t)?;
        let mut words = self.asked_and_said(&t)?;
        words.push_str(&self.changes_of(&t, &repo)?);
        words.push_str(&form(&repo)?);
        let is_pull = what == WordsFor::Pull;
        let results = if is_pull { self.results_of(&t, &repo)? } else { String::new() };
        words.push_str(&results);
        if is_pull {
            words.push_str(&template(&repo)?);
        }
        // The last thing it reads weighs the most: what was said in the task pulls the other way.
        words.push_str(if is_pull { IN_ITS_LANGUAGE } else { ONE_LANGUAGE });
        if is_pull && results.is_empty() {
            words.push_str(UNCHECKED);
        }
        let rules = if is_pull { include_str!("pull.md") } else { include_str!("commit.md") };
        Ok(Shown { rules, words })
    }

    fn asked_and_said(&self, t: &Task) -> Res<String> {
        let all = self.conversation(&t.id)?;
        let of = |kind: MessageKind| all.iter().filter(move |m| m.kind == kind);
        let asked: Vec<_> = of(MessageKind::User).map(|m| m.text.as_str()).collect();
        let end = of(MessageKind::Text).next_back().map(|m| m.text.as_str()).unwrap_or_default();
        let asked = truncate_text(&asked.join("\n\n"), ENOUGH_OF_ONE);
        Ok(quoted("what the person asked for", &asked)
            + &quoted("what its agent said at the end", &truncate_text(end, ENOUGH_OF_ONE)))
    }

    /// Its files, and their lines as far as they fit.
    fn changes_of(&self, t: &Task, repo: &Path) -> Res<String> {
        // Closing it left all of it there, whether its copy is gone or not.
        let work = Work::branch(repo, &t.branch);
        let mut changes = work.changes(&t.base)?;
        changes.retain(|c| !git::are_keys(repo, &c.path));
        let name = |c: &git::FileChange| {
            format!("{:?} {} +{} -{}\n", c.state, c.path, c.added, c.removed).to_lowercase()
        };
        let names: String = changes.iter().take(MOST_FILES * 4).map(name).collect();
        // Those with an example of the keys go by their name: some have more than an example.
        let is_read = |c: &&git::FileChange| !c.is_binary && !git::is_env(&c.path);
        let paths = changes.iter().filter(is_read).take(MOST_FILES).map(|c| c.path.as_str());
        let paths: Vec<_> = paths.collect();
        let mut all = quoted(&format!("the names of its {} files", changes.len()), &names);
        let mut left = ENOUGH;
        for patch in work.patches(&t.base, &paths)? {
            let patch = truncate_text(&patch, ENOUGH_OF_ONE);
            let long = patch.chars().count();
            if long > left {
                break;
            }
            left -= long;
            all.push_str(&quoted("changes", &patch));
        }
        Ok(all)
    }

    /// Only those of these very files: with others, nobody has checked them.
    fn results_of(&self, t: &Task, repo: &Path) -> Res<String> {
        let all = self.checked(t, &git::tree_of(repo, &t.branch)?)?;
        if all.iter().all(|(_, state)| state.is_none()) {
            return Ok(String::new());
        }
        let line = |(name, state): &(String, Option<StepState>)| {
            let how = match state {
                Some(StepState::Passed) => "passed",
                Some(StepState::Failed) => "failed",
                Some(StepState::Unfinished) => "it did not finish",
                _ => "nobody ran it",
            };
            format!("- {name}: {how}\n")
        };
        Ok(quoted("results of the checks", &all.iter().map(line).collect::<String>()))
    }
}

/// How the project writes its commits.
fn form(repo: &Path) -> Res<String> {
    let read = read_in(repo);
    let told = TOLD.iter().filter(|file| is_itself(repo, file)).filter_map(|file| {
        let text = about_commits(&read(file)?);
        let name = format!("what {file} says of commits");
        (!text.trim().is_empty()).then(|| quoted(&name, &text))
    });
    Ok(told.collect::<String>() + &quoted("its last commits", &git::last_subjects(repo)?))
}

/// The one that GitHub would put in the box.
fn template(repo: &Path) -> Res<String> {
    let is_it = |path: &String| {
        let path = path.to_lowercase();
        ["", ".github/", "docs/"].iter().any(|at| path == format!("{at}pull_request_template.md"))
    };
    let mut files = Work::Copy(repo).files()?.into_iter();
    let found = files.find(|path| is_it(path) && is_itself(repo, path));
    let text = found.and_then(|path| read_in(repo)(&path));
    Ok(text
        .map(|text| quoted("template", &truncate_text(&text, ENOUGH_OF_ONE)))
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_link_does_not_lead_to_the_keys_of_the_person() {
        let folder = crate::common::TestFolder::new();
        let git = |args: &[&str]| {
            let name = ["-c", "user.name=p", "-c", "user.email=p@example.invalid"];
            let all = [&name[..], &["-c", "commit.gpgsign=false"], args].concat();
            std::process::Command::new("git").args(all).current_dir(&*folder).output().unwrap()
        };
        std::fs::write(folder.join(".env"), "KEY=secret # not in a commit").unwrap();
        std::fs::write(folder.join("AGENTS.md"), "Each commit, in English.").unwrap();
        for link in ["CLAUDE.md", "pull_request_template.md"] {
            std::os::unix::fs::symlink(".env", folder.join(link)).unwrap();
        }
        git(&["init", "-q"]);
        git(&["add", "AGENTS.md", "CLAUDE.md", "pull_request_template.md"]);
        git(&["commit", "-qm", "start"]);
        let words = form(&folder).unwrap() + &template(&folder).unwrap();
        assert!(!words.contains("secret") && words.contains("in English"), "{words}");
    }

    #[test]
    fn only_what_is_said_of_commits_is_taken_from_the_instructions() {
        let told = "# Shop\n\nReact in front.\n\n## Commits\n\n- `[Fix]: Keep the dates`, in English, for each commit.\r\n\r\nOne pull request for each thing.\n\nThe practice of prudence.";
        let said = about_commits(told);
        assert_eq!(
            said,
            "## Commits\n\n- `[Fix]: Keep the dates`, in English, for each commit.\n\nOne pull request for each thing."
        );
        assert_eq!(about_commits("# Shop\n\nRun `npm test`."), "");
    }
}
