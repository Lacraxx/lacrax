//! What the history keeps by its name, besides its tables.

use super::{Db, NamedAccount, Settings};
use crate::{
    ai::Ai,
    common::{Reason, Res},
};
use serde::{Serialize, de::DeserializeOwned};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug)]
pub enum Key {
    Settings,
    /// Where the person left the window.
    Window,
    /// What a version brings, until the person has seen it.
    News,
    /// The task that was open when an update closed the window.
    Reopen,
    /// The version that went in with the window closed, and when.
    Hidden,
    /// The person was told that closing the window does not close Lacrax.
    ToldItStays,
    /// The accounts of the person, once there is more than one of the same AI.
    Accounts,
    /// As each AI last said it.
    Account(Ai),
    Limits(Ai),
    Session(Ai),
}

impl Key {
    /// As it is written there. Claude, which was alone, has the plain names.
    fn name(self) -> Cow<'static, str> {
        let of = |ai: Ai, what: &'static str| match ai {
            Ai::CLAUDE => what.into(),
            _ => format!("{ai}_{what}").into(),
        };
        match self {
            Self::Settings => "settings".into(),
            Self::Window => "window".into(),
            Self::News => "news".into(),
            Self::Reopen => "reopen".into(),
            Self::Hidden => "hidden".into(),
            Self::ToldItStays => "told-it-stays".into(),
            Self::Accounts => "accounts".into(),
            Self::Account(ai) => of(ai, "account"),
            Self::Limits(ai) => of(ai, "limits"),
            Self::Session(ai) => of(ai, "session"),
        }
    }
}

impl Db {
    pub fn data<T: DeserializeOwned>(&self, key: Key) -> Option<T> {
        let ask = "select value from data where name = ?1";
        let value: String = self.one(ask, [key.name()], |r| r.get("value")).ok()??;
        serde_json::from_str(&value).ok()
    }

    pub fn set_data(&self, key: Key, value: &impl Serialize) -> Res<()> {
        let t = serde_json::to_string(value).map_err(|x| Reason::HistoryError.with(x))?;
        self.change("insert or replace into data values (?1, ?2)", [&*key.name(), &t])
    }

    pub fn forget_data(&self, key: Key) -> Res<()> {
        self.change("delete from data where name = ?1", [key.name()])
    }

    /// Those with a name, also the ones that were taken out: nobody else is called like them.
    pub fn named_accounts(&self) -> Vec<NamedAccount> {
        self.data(Key::Accounts).unwrap_or_default()
    }

    /// Everyone that can be given a task, those of the same AI together.
    pub fn everyone(&self) -> Vec<(Ai, String)> {
        let named = self.named_accounts();
        // Until somebody signs in to it, its number tells it from the others.
        let name = |ai: Ai| {
            let own = named.iter().find(|n| n.ai == ai && !n.name.is_empty());
            own.map_or_else(|| ai.account.to_string(), |n| n.name.clone())
        };
        let others =
            |ai: Ai| named.iter().filter(move |n| !n.is_gone && n.ai.first() == ai && n.ai != ai);
        Ai::ALL
            .into_iter()
            .flat_map(|ai| {
                let more: Vec<_> = others(ai).map(|n| (n.ai, name(n.ai))).collect();
                // Alone, it needs none.
                let own = if more.is_empty() { String::new() } else { name(ai) };
                std::iter::once((ai, own)).chain(more)
            })
            .collect()
    }

    /// Whatever was going to be done with it is for the first one from now on.
    pub fn forget_account(&self, ai: Ai) -> Res<()> {
        self.together(|| {
            let named = self.named_accounts().into_iter();
            let named = named.map(|n| NamedAccount { is_gone: n.is_gone || n.ai == ai, ..n });
            self.set_data(Key::Accounts, &named.collect::<Vec<_>>())?;
            [Key::Account(ai), Key::Limits(ai), Key::Session(ai)]
                .into_iter()
                .try_for_each(|key| self.forget_data(key))?;
            let settings = self.settings();
            if settings.ai == ai {
                self.set_data(Key::Settings, &Settings { ai: ai.first(), ..settings })?;
            }
            self.change("update agents set ai = ?2 where ai = ?1", [ai, ai.first()])?;
            self.change("update saved set ai = ?2 where ai = ?1", [ai, ai.first()])
        })
    }

    pub fn settings(&self) -> Settings {
        self.data(Key::Settings).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_kept_before_is_found_by_the_same_name() {
        let own = [Key::Settings, Key::Window, Key::News, Key::Reopen, Key::Hidden, Key::Accounts];
        let of = |ai| [Key::Account(ai), Key::Limits(ai), Key::Session(ai)];
        let all = own.into_iter().chain([Key::ToldItStays]).chain(Ai::ALL.into_iter().flat_map(of));
        let names: Vec<_> = all.map(Key::name).collect();
        let expected = "settings window news reopen hidden accounts told-it-stays account limits session \
                        codex_account codex_limits codex_session";
        assert_eq!(names.join(" "), expected);
        let second = Ai::from_text("claude-2").unwrap();
        assert_eq!(Key::Limits(second).name(), "claude-2_limits");
    }
}
