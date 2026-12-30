//! What it is shown of a task to write those words.

use crate::{
    ai::{Message, MessageKind},
    common::{Reason, Res, truncate_text},
    engine::{Engine, agents::quoted, turns::first_line},
};

/// In letters. All that it is shown is paid for.
const ENOUGH: usize = 4_000;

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
    quoted("what the person asked for", &truncate_text(&asked.join("\n\n"), ENOUGH))
        + &quoted("what its agent did", &truncate_text(&all, ENOUGH * 2))
        + &quoted("what its agent said at the end", &truncate_text(end, ENOUGH))
}

impl Engine {
    pub(super) fn shown_for(&self, id: &str, language: &str) -> Res<String> {
        // Only of the last thing that happened: with something asked for since, it is late.
        let aside = self.conversation(id)?.pop().and_then(|m| m.aside);
        let aside = aside.ok_or(Reason::RequestGone)?;
        Ok(attempt(&aside.messages) + &format!("\nWrite in {language}.\n"))
    }
}
