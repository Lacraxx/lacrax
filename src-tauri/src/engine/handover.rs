//! Another AI goes on with a conversation: where it begins, and what it is told of what was said.

use super::{Engine, review};
use crate::{
    ai::{Ai, Message, MessageKind, Verb},
    common::{Reason, Res, truncate_text},
    db::{Task, Turn},
};
use std::fs;
use uuid::Uuid;

/// In characters, which is half of the smallest window there is: the rest is for its work.
const MOST: usize = 300_000;
/// Of each thing that was done. What a file had in it is in the file.
const MOST_OF_A_STEP: usize = 300;

const LONGER: &str = "[It was longer, and what came before this is left out.]";
const NOW: &str = "[And this is what the person asks for now:]";

/// Each one by its name: that is how the person knows them, and what comes back in the answer.
fn opening(untold: &[Turn], now: Ai, is_from_the_start: bool) -> String {
    let me = now.name();
    // With another account it is the same one to the person, in a session that it does not know.
    let other = untold.iter().rev().map(|x| x.ai.name()).find(|name| *name != me);
    let is_mine_too = untold.iter().any(|x| x.ai.name() == me);
    let what = match (other, is_from_the_start) {
        (Some(other), true) => format!(
            "Until now {other} has answered in this conversation, and from here on it is you, {me}. Below is all that was \
             said in it, and what was done"
        ),
        (Some(other), false) => format!(
            "Since your last answer here {other} has gone on with this conversation, and from here on it is you again, {me}. \
             Below is what was said meanwhile, and what was done"
        ),
        (None, true) => "You have been answering in this conversation from another session, and you go on with it here. Below \
             is all that was said in it, and what was done"
            .into(),
        (None, false) => "Since your last answer here you have gone on with this conversation from another session, and now \
             you go on with it here. Below is what was said meanwhile, and what was done"
            .into(),
    };
    let mine = if is_mine_too {
        format!(" What is under {me} is yours: you said it, and you did it.")
    } else {
        String::new()
    };
    let named = other.map_or(String::new(), |other| {
        format!("if what {other} said comes up, call it {other}, and ")
    });
    format!(
        "[{what}, each part under the name of whoever said it. \"The person\" is who you talk to, and they have read all of \
         it.{mine} Take it as known: do none of it again, and do not tell it back. To them it is one conversation: {named}say \
         nothing of these lines nor of how you know. Whatever changed is already in the files.]"
    )
}

/// A step in one line, as another AI reads it.
fn step(m: &Message) -> String {
    let did = match m.verb {
        Some(Verb::Read) => "Read",
        Some(Verb::Edit) => "Edited",
        Some(Verb::Write) => "Wrote",
        Some(Verb::Delete) => "Deleted",
        Some(Verb::Run) => "Ran",
        Some(Verb::Search) => "Searched for",
        Some(Verb::Open) => "Opened",
        Some(Verb::Delegate) => "Had a helper do",
        Some(Verb::Propose) => return format!("- Proposed this plan:\n{}", m.text),
        Some(Verb::Use) | None => "Used",
    };
    let how = if m.denied.is_some() {
        " (it was not allowed, and was not done)"
    } else if m.error {
        " (it failed)"
    } else if m.unfinished {
        " (it did not finish)"
    } else {
        ""
    };
    format!("- {did} {}{how}", truncate_text(&m.text.replace('\n', " "), MOST_OF_A_STEP))
}

impl Engine {
    /// It comes now, or came and was stopped before it said or did anything with what it read.
    pub(super) fn is_new_here(&self, t: &Task, ai: Ai, turns: &[Turn]) -> bool {
        let came = turns.iter().rposition(|x| x.ai != ai).map_or(0, |i| i + 1);
        let has_said = |x: &Turn| {
            self.with_reader(t, &x.id, |l| {
                l.read(&self.run(&x.id).events());
                !l.kept.is_empty()
            })
        };
        ai != t.ai || came > 0 && !turns[came..].iter().any(has_said)
    }

    /// The task, as that AI goes on with it: from the last thing that it keeps here, if it was.
    pub(super) fn hand_to(&self, t: &Task, ai: Ai, turns: &[Turn]) -> Res<Task> {
        // The session and the model that it names are of the other one.
        let (session, actual_model) = Default::default();
        let to = Task { ai, session, actual_model, ..t.clone() };
        self.begin_after(&to, turns)
    }

    /// The same AI, as it was after those turns.
    pub(super) fn begin_after(&self, t: &Task, turns: &[Turn]) -> Res<Task> {
        let (session, forks_at) = self.last_known(t, turns)?.unwrap_or_default();
        let session_started = !session.is_empty();
        let session = if session_started { session } else { Uuid::new_v4().to_string() };
        Ok(Task { session, session_started, forks_at, ..t.clone() })
    }

    /// Before what it is asked for now, whatever it does not know of the conversation.
    pub(super) fn brief(&self, t: &Task, turns: &[Turn], turn: &Turn) -> Res<()> {
        let untold = self.untold(t, turns);
        if untold.iter().all(|x| x.ai == t.ai) {
            return self.tell_again(untold, turn);
        }
        let is_from_the_start = untold.len() == turns.len();
        let (said, is_cut) = self.whole_of(t, untold);
        let first = opening(untold, t.ai, is_from_the_start);
        let longer = if is_cut { format!("{LONGER}\n\n") } else { String::new() };
        if is_cut {
            fs::write(self.run(&turn.id).cut(), "").map_err(|e| Reason::PromptNotSaved.with(e))?;
        }
        self.tell_first(turn, &format!("{first}\n\n{longer}{said}\n\n{NOW}"))
    }

    /// What was said in those turns, and whether the first of them had to be left out.
    fn whole_of(&self, t: &Task, turns: &[Turn]) -> (String, bool) {
        let (mut all, mut room, mut is_cut) = (Vec::new(), MOST, false);
        for turn in turns.iter().rev() {
            let said = self.told_to_another(t, turn);
            let length = said.chars().count();
            if length > room {
                is_cut = true;
                // Of one that does not fit by itself, its end is what matters most.
                if all.is_empty() {
                    all.push(said.chars().skip(length - room).collect());
                }
                break;
            }
            room -= length;
            all.push(said);
        }
        all.reverse();
        (all.join("\n\n"), is_cut)
    }

    /// What the person asked for, what came with it, and what its AI said and did.
    fn told_to_another(&self, t: &Task, turn: &Turn) -> String {
        let run = self.run(&turn.id);
        let mut all = Vec::new();
        if turn.clash.is_empty() {
            let images = run.images().into_iter().map(|path| path.display().to_string());
            let files = self.attached_of(turn).into_iter().map(|x| x.path);
            let given: String = images.chain(files).map(|path| format!("\n- {path}")).collect();
            let given = if given.is_empty() { given } else { format!("\n\nIt came with:{given}") };
            all.push(format!("# The person\n\n{}{given}", review::asked_in(turn)));
        }
        all.push(format!("# {}", turn.ai.name()));
        // Nobody is at work in it any more, also if nobody has closed it yet.
        let over = Turn { closed: true, ..turn.clone() };
        for m in self.said_in(t, &over, &mut Vec::new()) {
            match m.kind {
                MessageKind::Text => all.push(m.text),
                MessageKind::Action => all.push(step(&m)),
                MessageKind::Said => all.push(format!("# The person, meanwhile\n\n{}", m.text)),
                _ => {}
            }
        }
        let has_ended =
            self.with_reader(t, &turn.id, |l| l.finish.as_ref().is_some_and(|f| !f.error));
        if !has_ended {
            all.push("(It was stopped here, before it had ended.)".into());
        }
        all.join("\n\n").replace("\n\n- ", "\n- ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::permissions::Denier;

    #[test]
    fn a_step_is_told_in_one_line_with_how_it_ended() {
        let did = |verb, text: &str| Message {
            kind: MessageKind::Action,
            verb: Some(verb),
            text: text.into(),
            ..Default::default()
        };
        assert_eq!(step(&did(Verb::Edit, "src/cart.ts")), "- Edited src/cart.ts");
        let failed = Message { error: true, ..did(Verb::Run, "npm test\nnpm run lint") };
        assert_eq!(step(&failed), "- Ran npm test npm run lint (it failed)");
        let denied =
            Message { denied: Some(Denier::Person), error: true, ..did(Verb::Run, "git push") };
        assert_eq!(step(&denied), "- Ran git push (it was not allowed, and was not done)");
        let long = step(&did(Verb::Run, &"x".repeat(2000)));
        assert!(long.chars().count() < 320, "{}", long.len());
        let plan = step(&did(Verb::Propose, "First this\nThen that"));
        assert!(plan.ends_with("First this\nThen that"), "a plan is there whole: {plan}");
    }
}
