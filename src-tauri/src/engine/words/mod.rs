//! What an AI writes when the person presses its button: it fills a box in, and does nothing else.

mod shown;

use super::{Engine, asked::object_in, turns::first_line};
use crate::{
    ai::{self, Ai, Run},
    common::{Reason, Res, is_hidden, lock},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::Path, sync::Mutex, thread::sleep, time::Duration};
use uuid::Uuid;

/// Apart from the turns: nothing of it is kept, so whatever is there when Lacrax opens is old.
const FOLDER: &str = "words";
const LONGEST: usize = 200;
const LONGEST_TEXT: usize = 20_000;
const MOST_TO_AVOID: usize = 4;
/// How what the person does not want begins, in the languages of the window.
const BEGINS: [&str; 2] = ["I do not want it to ", "No quiero que "];

/// The box that it fills in.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum WordsFor {
    /// The message of the commit that the person makes after merging.
    Commit,
    Pull,
    /// What they do not want again, after going back.
    Avoid,
}

/// What it wrote, for the person to use it, change it or leave it.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Words {
    /// Of the pull request, or the whole message of the commit.
    pub title: String,
    pub text: String,
    pub avoid: Vec<ToAvoid>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ToAvoid {
    /// "install idb-keyval"
    pub did: String,
    /// "without installing idb-keyval"
    pub without: String,
}

/// Who is writing right now, for which box of which task.
pub(super) type Writing = Mutex<HashMap<(String, WordsFor), Writer>>;

pub(super) struct Writer {
    id: String,
    /// Nothing: what it is going to be shown is still being gathered.
    process: Option<(u32, u64)>,
}

impl Writer {
    fn stop(&self) {
        if let Some((pid, since)) = self.process {
            ai::stop(pid, since);
        }
    }
}

pub(super) fn forget_old(home: &Path) {
    let _ = fs::remove_dir_all(home.join(FOLDER));
}

/// Windows takes a moment to let go of what a stopped program had open.
fn forget(folder: &Path) {
    for _ in 0..20 {
        if fs::remove_dir_all(folder).is_ok() || !folder.exists() {
            return;
        }
        sleep(Duration::from_millis(50));
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Answer {
    title: String,
    text: String,
    avoid: Vec<Said>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Said {
    /// "I do not want it to install idb-keyval"
    sentence: String,
    did: String,
    without: String,
}

impl Said {
    /// Cut here from the whole sentence: on its own, it does not always go with how it begins.
    fn ending(&self) -> &str {
        let ends = |begin: &&str| {
            let start = self.sentence.get(..begin.len())?;
            start.eq_ignore_ascii_case(begin).then(|| &self.sentence[begin.len()..])
        };
        BEGINS.iter().find_map(ends).unwrap_or(&self.did)
    }
}

/// One line, with nothing in it that is not seen when it is read.
fn line(text: &str, most: usize) -> String {
    first_line(&text.trim().replace(|c| is_hidden(c) && c != '\n', ""), most)
}

fn read_answer(what: WordsFor, said: &str) -> Res<Words> {
    let answer: Answer = object_in(said).ok_or(Reason::WordsUnclear)?;
    let text = answer.text.trim().replace(|c| is_hidden(c) && !"\n\t".contains(c), "");
    let words = Words { title: line(&answer.title, LONGEST), ..Default::default() };
    let is_empty = match what {
        WordsFor::Commit => words.title.is_empty(),
        WordsFor::Pull => words.title.is_empty() || text.is_empty(),
        WordsFor::Avoid => false,
    };
    if is_empty {
        return Err(Reason::WordsUnclear.into());
    }
    Ok(match what {
        WordsFor::Commit => words,
        WordsFor::Pull => Words { text: text.chars().take(LONGEST_TEXT).collect(), ..words },
        WordsFor::Avoid => Words { avoid: to_avoid(answer.avoid), ..Default::default() },
    })
}

fn to_avoid(all: Vec<Said>) -> Vec<ToAvoid> {
    let tidy = |text: &str| line(&text.replace('`', ""), 80).trim_end_matches('.').to_owned();
    let mut kept: Vec<ToAvoid> = Vec::new();
    for one in all {
        let one = ToAvoid { did: tidy(one.ending()), without: tidy(&one.without) };
        let is_told = !one.did.is_empty() && !one.without.is_empty();
        if is_told && !kept.iter().any(|k| k.without == one.without) {
            kept.push(one);
        }
    }
    kept.truncate(MOST_TO_AVOID);
    kept
}

impl Engine {
    /// Waits for what it writes. Nothing: it was stopped, or asked for again, and this is old.
    pub fn propose_words(
        &self,
        id: &str,
        what: WordsFor,
        ai: Ai,
        model: &str,
        language: &str,
    ) -> Res<Option<Words>> {
        let key = (id.to_owned(), what);
        let one = Uuid::new_v4().to_string();
        let before = {
            let mut writing = lock(&self.writing);
            if self.is_leaving() {
                return Err(Reason::TaskBusy.into());
            }
            // From here on it can be stopped, also before there is any process.
            writing.insert(key.clone(), Writer { id: one.clone(), process: None })
        };
        if let Some(before) = before {
            before.stop();
        }
        let said = self.shown_for(id, what, language).and_then(|shown| {
            let run = Run::new(self.home.join(FOLDER).join(&one));
            self.written(&key, &one, &run, |run| {
                self.ask_only(run, ai, model, shown.rules, &shown.words)
            })?;
            let said = self.heard(&run, ai);
            forget(run.folder());
            said
        });
        let is_wanted = {
            let mut writing = lock(&self.writing);
            let is_it = writing.get(&key).is_some_and(|w| w.id == one);
            is_it && writing.remove(&key).is_some()
        };
        if !is_wanted {
            return Ok(None);
        }
        read_answer(what, &said?).map(Some)
    }

    /// Opens it, unless nobody wants it any more, and waits until it ends.
    fn written(
        &self,
        key: &(String, WordsFor),
        one: &str,
        run: &Run,
        open: impl FnOnce(&Run) -> Res<(u32, u64)>,
    ) -> Res<()> {
        let (pid, since) = {
            // As whoever closes Lacrax: either it is not opened, or it is stopped with the rest.
            let _step = self.lock_step();
            let mut writing = lock(&self.writing);
            let Some(mine) = writing.get_mut(key).filter(|w| w.id == one) else { return Ok(()) };
            let process = open(run)?;
            mine.process = Some(process);
            process
        };
        while ai::is_alive(pid, since) {
            sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    pub fn stop_words(&self, id: &str, what: WordsFor) {
        let one = lock(&self.writing).remove(&(id.to_owned(), what));
        if let Some(one) = one {
            one.stop();
        }
    }

    /// Lacrax is closing for good.
    pub(super) fn stop_all_words(&self) {
        let all: Vec<_> = lock(&self.writing).drain().collect();
        all.iter().for_each(|(_, one)| one.stop());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_title_is_one_line_with_nothing_hidden_in_it() {
        let read = |title: &str| {
            let said = format!("Here:\n```json\n{}\n```", json!({ "title": title }));
            read_answer(WordsFor::Commit, &said).map(|w| w.title)
        };
        assert_eq!(read(" [Fix]: Keep the dates \n\nMore").unwrap(), "[Fix]: Keep the dates");
        assert_eq!(read("Keep \u{202e}setad\u{200b}").unwrap(), "Keep setad");
        for bad in ["", "  ", "\u{200b}"] {
            assert_eq!(read(bad).unwrap_err().reason, Reason::WordsUnclear, "{bad:?}");
        }
        for bad in ["", "I cannot", "{", "} {", "{\"title\": 3}"] {
            let failed = read_answer(WordsFor::Commit, bad).unwrap_err();
            assert_eq!(failed.reason, Reason::WordsUnclear, "{bad:?}");
        }
    }

    #[test]
    fn a_pull_request_has_its_title_and_its_text() {
        let read = |title: &str, text: &str| {
            read_answer(WordsFor::Pull, &json!({"title": title, "text": text}).to_string())
        };
        let words =
            read("Keep the dates", "They were lost.\n\n- Now\tthey stay\u{202e}\n").unwrap();
        assert_eq!(words.text, "They were lost.\n\n- Now\tthey stay");
        assert!(read("Keep the dates", " ").is_err() && read("", "They were lost.").is_err());
    }

    #[test]
    fn only_what_can_be_told_both_ways_is_offered_to_avoid() {
        let one = |did: &str, without: &str| json!({"did": did, "without": without});
        let all = json!({"avoid": [one("install `kv`.", "without installing `kv`."), one("wait", ""), one("add kv", "without installing kv"),
            one("a", "b"), one("c", "d"), one("e", "f"), one("g", "h")]});
        let read = |said: &str| read_answer(WordsFor::Avoid, said).unwrap().avoid;
        let told: Vec<_> = read(&all.to_string()).into_iter().map(|x| x.without).collect();
        assert_eq!(told, ["without installing kv", "b", "d", "f"]);
        assert!(read("{\"avoid\": []}").is_empty());
    }

    #[test]
    fn what_it_did_ends_the_sentence_of_the_person() {
        let did = |sentence: &str| {
            let one = json!({"sentence": sentence, "did": "crear kv", "without": "sin kv"});
            let said = json!({ "avoid": [one] }).to_string();
            read_answer(WordsFor::Avoid, &said).unwrap().avoid[0].did.clone()
        };
        assert_eq!(did("No quiero que cree `kv`."), "cree kv");
        assert_eq!(did("i do not want it to add kv"), "add kv");
        for other in ["", "No quiero qué", "Ich möchte nicht, dass es kv hinzufügt"] {
            assert_eq!(did(other), "crear kv", "{other:?}");
        }
    }
}
