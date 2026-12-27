//! The AI that says how a project is checked: what it is shown, and what it proposes.

use super::{read_in, scripts, tidy};
use crate::{
    ai::{self, Ai, EventReader, Launch},
    common::{Problem, Reason, Res, now, truncate_text},
    db::{Check, CheckAsking, CheckProposal, Checks},
    engine::{Engine, agents::quoted, turns::first_line, watch::ending},
    git::{Work, is_env},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::Path};
use uuid::Uuid;

/// It has no tools: it only answers, and the person decides.
const PROPOSING: &str = include_str!("proposing.md");

/// What a project says of itself, at its top.
const TOLD: [&str; 4] = ["README.md", "AGENTS.md", "CLAUDE.md", "CONTRIBUTING.md"];
/// What says which commands there are, also in a folder of it.
const MANIFESTS: [&str; 9] = [
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "go.mod",
    "Makefile",
    "justfile",
    "pubspec.yaml",
    "composer.json",
    "pom.xml",
];
const CI: &str = ".github/workflows/";

/// In letters, of each file. Everything that it is shown is paid for.
const ENOUGH: usize = 12_000;
const MOST_NAMES: usize = 400;
const MOST_CHECKS: usize = 8;

/// What the AI is shown of a project, and the files that were opened for it. Never a ".env".
fn shown(folder: &Path) -> Res<(String, Vec<String>)> {
    let mut files = Work::Copy(folder).files()?;
    files.retain(|f| !is_env(f));
    let is_near = |f: &str, most: usize| f.matches('/').count() <= most;
    let name = |f: &str| f.rsplit('/').next().unwrap_or_default().to_owned();
    let is_manifest = |f: &&String| is_near(f, 2) && MANIFESTS.contains(&name(f).as_str());
    let (mut top, mut inner): (Vec<_>, Vec<_>) =
        files.iter().filter(is_manifest).partition(|f| is_near(f, 0));
    inner.truncate(4);
    top.extend(inner);
    let of_ci = files.iter().filter(|f| f.starts_with(CI) && is_near(f, 2)).take(4);
    let told = files.iter().filter(|f| TOLD.contains(&f.as_str()));
    // A link can lead to what was left out by its name.
    let is_itself =
        |f: &&String| fs::symlink_metadata(folder.join(f)).is_ok_and(|about| about.is_file());
    let opened = top.into_iter().chain(of_ci).chain(told).filter(is_itself);
    let names = files[..files.len().min(MOST_NAMES)].join("\n");
    let mut all = quoted(&format!("the names of its {} files", files.len()), &names);
    let (read, mut seen) = (read_in(folder), Vec::new());
    for path in opened {
        if let Some(text) = read(path) {
            all.push_str(&quoted(path, &truncate_text(&text, ENOUGH)));
            seen.push(path.clone());
        }
    }
    Ok((all, seen))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    checks: Vec<Value>,
    has_tests: bool,
    note: String,
}

/// What it answered, as the person will read it: only what could run in that project.
fn read_answer(text: &str, folder: &Path) -> Res<CheckProposal> {
    let unclear = || Problem::from(Reason::ChecksUnclear);
    // Models dress it up now and then, in a block of code.
    let (from, to) = (text.find('{').ok_or_else(unclear)?, text.rfind('}').ok_or_else(unclear)?);
    let answer: Answer =
        serde_json::from_str(text.get(from..=to).ok_or_else(unclear)?).map_err(|_| unclear())?;
    let said = answer.checks.len();
    let mut checks: Vec<Check> = Vec::new();
    for one in answer.checks {
        // One that is not understood goes away, and the rest are still worth reading.
        let Ok(c) = serde_json::from_value::<Check>(one).map_err(|_| unclear()).and_then(tidy)
        else {
            continue;
        };
        let is_there = scripts::gone(&c.command, read_in(folder)).is_none();
        if is_there && !checks.iter().any(|k| k.command == c.command) {
            checks.push(c);
        }
    }
    if checks.is_empty() && said > 0 {
        return Err(unclear());
    }
    checks.truncate(MOST_CHECKS);
    let note = first_line(&answer.note, 200);
    Ok(CheckProposal { checks, note, has_tests: answer.has_tests, ..Default::default() })
}

fn request(shown: &str, before: &[Check], asked: &str, language: &str) -> String {
    let mut all = format!("What there is in the project:\n{shown}");
    if !before.is_empty() {
        all.push_str(&format!("\nHow it is checked now:\n{}\n", json!(before)));
    }
    if !asked.is_empty() {
        all.push_str(&format!("\nWhat the person asks to change:\n{asked}\n"));
    }
    all.push_str(&format!(
        "\nWrite \"name\", \"why\" and \"note\" in {language}, as you would to one person.\n"
    ));
    all
}

impl Engine {
    /// Asks an AI how a project is checked, or to change it as the person says. It runs nothing.
    pub fn propose_checks(
        &self,
        project: &str,
        ai: Ai,
        model: &str,
        asked: &str,
        language: &str,
    ) -> Res<()> {
        let folder = self.db().project(project)?.path;
        let program = self.program(ai)?;
        let (words, read) = shown(Path::new(&folder))?;
        let _step = self.lock_step();
        let c = self.db().checks(project)?;
        if c.asking.is_some() {
            // Pressed twice: whoever is on it goes on.
            return Ok(());
        }
        // What the person has in front is what they want to change.
        let before = c.proposal.map_or(c.list, |p| p.checks);
        let asked = asked.trim();
        let turn = Uuid::new_v4().to_string();
        let run = self.run(&turn);
        let failed = |e: std::io::Error| Reason::PromptNotSaved.with(e);
        fs::create_dir_all(run.folder()).map_err(failed)?;
        let opened = fs::write(run.instruction(), request(&words, &before, asked, language))
            .map_err(failed)
            .and_then(|()| {
                let launch = Launch {
                    run: &run,
                    folder: &self.home,
                    session: "",
                    is_new: true,
                    forks_at: "",
                    model,
                    effort: "",
                    permissions: "default",
                    seconds: 60,
                    rules: PROPOSING,
                    plugin: None,
                    reads: &[],
                    only_answers: true,
                };
                ai.launch(&program, &self.program, &launch)
            });
        let (pid, started_at) = opened.inspect_err(|_| {
            let _ = fs::remove_dir_all(run.folder());
        })?;
        let asking = CheckAsking {
            turn,
            pid,
            started_at,
            asked_at: now(),
            by: ai,
            asked: asked.into(),
            before,
            read,
        };
        let saved = self.change_checks(project, |c| (c.asking, c.problem) = (Some(asking), None));
        if saved.is_err() {
            // Nobody could hear it.
            ai::stop(pid, started_at);
        }
        saved
    }

    /// The person does not want to wait for it. What there was stays as it was.
    pub fn stop_proposing(&self, project: &str) -> Res<()> {
        let _step = self.lock_step();
        let c = self.db().checks(project)?;
        c.asking.map_or(Ok(()), |a| self.end_asking(project, &a, |_| {}))
    }

    pub(in crate::engine) fn stop_all_proposing(&self) -> Res<()> {
        let all = self.db().asking_checks()?;
        for c in all {
            if let Some(a) = &c.asking {
                self.end_asking(&c.project, a, |_| {})?;
            }
        }
        Ok(())
    }

    fn end_asking(
        &self,
        project: &str,
        a: &CheckAsking,
        change: impl FnOnce(&mut Checks),
    ) -> Res<()> {
        ai::stop(a.pid, a.started_at);
        self.change_checks(project, |c| {
            c.asking = None;
            change(c);
        })?;
        // What it was shown is not needed any more.
        let _ = fs::remove_dir_all(self.run(&a.turn).folder());
        Ok(())
    }

    /// Those that ended, also while Lacrax was closed, leave their proposal for the person.
    pub(super) fn follow_proposing(&self) -> Res<()> {
        let all = self.db().asking_checks()?;
        for a in all.iter().filter_map(|c| c.asking.as_ref().map(|a| (&c.project, a))) {
            if !ai::is_alive(a.1.pid, a.1.started_at) {
                self.hear_proposal(a.0, a.1)?;
            }
        }
        Ok(())
    }

    fn hear_proposal(&self, project: &str, a: &CheckAsking) -> Res<()> {
        let _step = self.lock_step();
        // Read with the lock taken: the person may have just stopped it.
        if self.db().checks(project)?.asking.as_ref() != Some(a) {
            return Ok(());
        }
        let run = self.run(&a.turn);
        let mut reader = EventReader::new(a.by, "");
        reader.read(&run.events());
        self.learn_limits(a.by, reader.new_limits())?;
        if let Some(finish) = &reader.finish {
            self.learn_session(a.by, finish)?;
        }
        let ended = ending(a.by, &run, reader.finish.as_ref(), reader.initialized);
        let folder = self.db().repo(project)?;
        let heard = ended.and_then(|text| read_answer(&text, Path::new(&folder)));
        self.end_asking(project, a, |c| match heard {
            Ok(p) => {
                c.proposal = Some(CheckProposal {
                    asked: a.asked.clone(),
                    before: a.before.clone(),
                    read: a.read.clone(),
                    by: a.by,
                    ..p
                });
            }
            Err(problem) => c.problem = Some(problem),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{common::TestFolder, db::When};

    const PACKAGE: &str = r#"{"scripts": {"test": "vitest"}}"#;

    #[test]
    #[cfg(unix)]
    fn a_link_does_not_lead_to_the_keys_of_the_person() {
        let folder = TestFolder::new();
        let git = |args: &[&str]| {
            std::process::Command::new("git").args(args).current_dir(&*folder).output().unwrap()
        };
        git(&["init", "-q"]);
        fs::write(folder.join(".env"), "KEY=secret").unwrap();
        fs::write(folder.join("README.md"), "The shop.").unwrap();
        std::os::unix::fs::symlink(".env", folder.join("CLAUDE.md")).unwrap();
        let (words, read) = shown(&folder).unwrap();
        assert!(!words.contains("secret") && words.contains("The shop."), "{words}");
        assert_eq!(read, ["README.md"]);
    }

    #[test]
    fn only_what_could_run_in_the_project_is_proposed() {
        let folder = TestFolder::new();
        fs::write(folder.join("package.json"), PACKAGE).unwrap();
        let one = |command: &str| json!({"name": "It", "command": command, "when": "always"});
        let said = json!({"checks": [one("npm test"), one("npm run gone"), one("npm test\nrm a"), {"when": "never"}, one("npm test")],
            "has_tests": true, "note": ""});
        let p = read_answer(&format!("Here:\n```json\n{said}\n```"), &folder).unwrap();
        let commands: Vec<_> = p.checks.iter().map(|c| c.command.as_str()).collect();
        assert_eq!((commands, p.has_tests), (vec!["npm test"], true));
        let none = r#"{"checks": [], "note": "Nothing checks it."}"#;
        let p = read_answer(none, &folder).unwrap();
        assert_eq!(
            (p.checks.len(), p.has_tests, p.note.as_str()),
            (0, false, "Nothing checks it.")
        );
        let gone = json!({"checks": [one("npm run gone")]}).to_string();
        for bad in ["", "I cannot", "{", "} {", "{\"checks\": 3}", &gone] {
            let failed = read_answer(bad, &folder).unwrap_err();
            assert_eq!(failed.reason, Reason::ChecksUnclear, "{bad:?}");
        }
        let place =
            json!({"checks": [{"command": "npm test", "when": "paths", "paths": ["src/**"]}]});
        let p = read_answer(&place.to_string(), &folder).unwrap();
        assert_eq!((p.checks[0].when, &p.checks[0].paths[..]), (When::Paths, &["src/".into()][..]));
    }
}
