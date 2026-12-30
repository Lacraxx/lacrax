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
const MOST_TO_AVOID: usize = 4;
/// How what the person does not want begins, in the languages of the window.
const BEGINS: [&str; 2] = ["I do not want it to ", "No quiero que "];

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ToAvoid {
    /// "install idb-keyval"
    pub did: String,
    /// "without installing idb-keyval"
    pub without: String,
}

/// Who is writing right now, by its task.
pub(super) type Writing = Mutex<HashMap<String, Writer>>;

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

fn read_answer(said: &str) -> Res<Vec<ToAvoid>> {
    let answer: Answer = object_in(said).ok_or(Reason::WordsUnclear)?;
    Ok(to_avoid(answer.avoid))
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
    /// Waits for what its AI writes. Nothing: it was stopped, or asked for again, and this is old.
    pub fn propose_to_avoid(
        &self,
        id: &str,
        ai: Ai,
        model: &str,
        language: &str,
    ) -> Res<Option<Vec<ToAvoid>>> {
        let one = Uuid::new_v4().to_string();
        let before = {
            let mut writing = lock(&self.writing);
            if self.is_leaving() {
                return Err(Reason::TaskBusy.into());
            }
            // From here on it can be stopped, also before there is any process.
            writing.insert(id.to_owned(), Writer { id: one.clone(), process: None })
        };
        if let Some(before) = before {
            before.stop();
        }
        let said = self.shown_for(id, language).and_then(|shown| {
            let run = Run::new(self.home.join(FOLDER).join(&one));
            self.written(id, &one, &run, |run| {
                self.ask_only(run, ai, model, include_str!("avoid.md"), &shown)
            })?;
            let said = self.heard(&run, ai);
            forget(run.folder());
            said
        });
        let is_wanted = {
            let mut writing = lock(&self.writing);
            let is_it = writing.get(id).is_some_and(|w| w.id == one);
            is_it && writing.remove(id).is_some()
        };
        if !is_wanted {
            return Ok(None);
        }
        read_answer(&said?).map(Some)
    }

    /// Opens it, unless nobody wants it any more, and waits until it ends.
    fn written(
        &self,
        task: &str,
        one: &str,
        run: &Run,
        open: impl FnOnce(&Run) -> Res<(u32, u64)>,
    ) -> Res<()> {
        let (pid, since) = {
            // As whoever closes Lacrax: either it is not opened, or it is stopped with the rest.
            let _step = self.lock_step();
            let mut writing = lock(&self.writing);
            let Some(mine) = writing.get_mut(task).filter(|w| w.id == one) else { return Ok(()) };
            let process = open(run)?;
            mine.process = Some(process);
            process
        };
        while ai::is_alive(pid, since) {
            sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    pub fn stop_to_avoid(&self, id: &str) {
        let one = lock(&self.writing).remove(id);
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
    fn what_cannot_be_read_is_told_and_nothing_hidden_goes_in_a_button() {
        for bad in ["", "I cannot", "{", "} {", "{\"avoid\": 3}"] {
            assert_eq!(read_answer(bad).unwrap_err().reason, Reason::WordsUnclear, "{bad:?}");
        }
        let one = json!({"did": "add \u{202e}kv\u{200b}", "without": "without kv \n\nMore"});
        let said = format!("Here:\n```json\n{}\n```", json!({ "avoid": [one] }));
        let kept = &read_answer(&said).unwrap()[0];
        assert_eq!((kept.did.as_str(), kept.without.as_str()), ("add kv", "without kv"));
    }

    #[test]
    fn only_what_can_be_told_both_ways_is_offered_to_avoid() {
        let one = |did: &str, without: &str| json!({"did": did, "without": without});
        let all = json!({"avoid": [one("install `kv`.", "without installing `kv`."), one("wait", ""), one("add kv", "without installing kv"),
            one("a", "b"), one("c", "d"), one("e", "f"), one("g", "h")]});
        let read = |said: &str| read_answer(said).unwrap();
        let told: Vec<_> = read(&all.to_string()).into_iter().map(|x| x.without).collect();
        assert_eq!(told, ["without installing kv", "b", "d", "f"]);
        assert!(read("{\"avoid\": []}").is_empty());
    }

    #[test]
    fn what_it_did_ends_the_sentence_of_the_person() {
        let did = |sentence: &str| {
            let one = json!({"sentence": sentence, "did": "crear kv", "without": "sin kv"});
            let said = json!({ "avoid": [one] }).to_string();
            read_answer(&said).unwrap()[0].did.clone()
        };
        assert_eq!(did("No quiero que cree `kv`."), "cree kv");
        assert_eq!(did("i do not want it to add kv"), "add kv");
        for other in ["", "No quiero qué", "Ich möchte nicht, dass es kv hinzufügt"] {
            assert_eq!(did(other), "crear kv", "{other:?}");
        }
    }
}
