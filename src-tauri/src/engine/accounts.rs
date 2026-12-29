//! With whose account each AI works, and what is left of its plan.

use super::Engine;
use crate::{
    ai::{self, Account, Ai, Finish, Limit},
    common::{Reason, Res, lock, now, winget},
    db::Key,
};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, path::Path};

/// As each AI last said it.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AiAccount {
    pub ai: Ai,
    pub account: Option<Account>,
    pub limits: Vec<Limit>,
}

/// Whether an AI lets anything through, as its tasks found out.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Session {
    #[default]
    Open,
    Ended,
    /// The person went to sign in: an account with no plan has no other way to prove it.
    Opening,
}

impl Engine {
    /// Asks an AI for the account, its models and what is left of the plan.
    pub fn refresh_account(&self, ai: Ai) -> Res<()> {
        let (mut account, limits) = ai.account(&self.program(ai)?, &self.home)?;
        let is_back = {
            let db = self.db();
            let session: Session = db.data(Key::Session(ai)).unwrap_or_default();
            // One that ended still says whose it is. What is used of its plan proves it is back.
            account.signed_in &= session != Session::Ended || !limits.is_empty();
            let is_back = session != Session::Open && account.signed_in;
            if is_back {
                db.set_data(Key::Session(ai), &Session::Open)?;
            }
            db.set_data(Key::Account(ai), &account)?;
            db.set_data(Key::Limits(ai), &limits)?;
            is_back
        };
        self.account_changed();
        if is_back {
            self.retry_signed_out(ai);
        }
        Ok(())
    }

    pub fn update_program(&self, ai: Ai) -> Res<()> {
        let program = self.program(ai)?;
        if !winget::brought(&program) {
            return ai.update(&program, &self.home);
        }
        // To the program itself, what winget brought is always up to date.
        let winget = winget::locate().ok_or(Reason::InstallerMissing)?;
        winget::run(&winget, "upgrade", ai.package(), drop)
    }

    /// Brings its program, which takes a minute or so, and says if it already has a session.
    pub fn install_program(&self, ai: Ai) -> Res<bool> {
        self.install_with(&winget::locate().ok_or(Reason::InstallerMissing)?, ai)
    }

    pub fn install_with(&self, winget: &Path, ai: Ai) -> Res<bool> {
        let has_opened = Cell::new(false);
        let opened = |pid| {
            lock(&self.installing).push((ai, pid, ai::since(pid)));
            has_opened.set(true);
        };
        let brought = winget::run(winget, "install", ai.package(), opened);
        let has_session = self.has_session(ai, brought);
        let mut installing = lock(&self.installing);
        // Whoever stops it takes it out of here, up to the last moment.
        let was_stopped = has_opened.get() && !installing.iter().any(|(own, ..)| *own == ai);
        installing.retain(|(own, ..)| *own != ai);
        if was_stopped { Err(Reason::StoppedByPerson.into()) } else { has_session }
    }

    /// Of one that winget has just brought. That it is here counts more than what winget says.
    fn has_session(&self, ai: Ai, brought: Res<()>) -> Res<bool> {
        if let Err(e) = self.program(ai) {
            return Err(brought.err().unwrap_or(e));
        }
        let is_known = self.refresh_account(ai).is_ok();
        let account: Option<Account> = self.db().data(Key::Account(ai));
        Ok(is_known && account.is_some_and(|a| a.signed_in))
    }

    pub fn stop_installing(&self, ai: Ai) {
        let mut installing = lock(&self.installing);
        let own: Vec<_> = installing.extract_if(.., |(own, ..)| *own == ai).collect();
        drop(installing);
        for (_, pid, since) in own {
            ai::stop(pid, since);
        }
    }

    /// In a window of its own, and it waits until that closes. False: here nobody can tell.
    pub fn sign_in(&self, ai: Ai) -> Res<bool> {
        let window = ai.sign_in(&self.program(ai)?)?;
        {
            let db = self.db();
            if db.data(Key::Session(ai)) == Some(Session::Ended) {
                db.set_data(Key::Session(ai), &Session::Opening)?;
            }
        }
        Ok(window.is_some_and(|mut window| window.wait().is_ok()))
    }

    /// Asked for its account, one without a session still says whose it is: here is where it shows.
    pub(super) fn learn_session(&self, ai: Ai, f: &Finish) -> Res<()> {
        let is_out = f.reason == Some(ai.signed_out());
        // Another failure says nothing of the session.
        if f.error && !is_out {
            return Ok(());
        }
        let db = self.db();
        if is_out || db.data(Key::Session(ai)) != Some(Session::Open) {
            db.set_data(Key::Session(ai), &if is_out { Session::Ended } else { Session::Open })?;
        }
        let account: Option<Account> = db.data(Key::Account(ai));
        if let Some(account) = account.filter(|a| a.signed_in == is_out) {
            db.set_data(Key::Account(ai), &Account { signed_in: !is_out, ..account })?;
            drop(db);
            self.account_changed();
        }
        Ok(())
    }

    pub(super) fn learn_limits(&self, ai: Ai, fresh: Vec<Limit>) -> Res<()> {
        if fresh.is_empty() {
            return Ok(());
        }
        let db = self.db();
        let known: Vec<Limit> = db.data(Key::Limits(ai)).unwrap_or_default();
        let limits = ai::merge_limits(known.clone(), fresh);
        if limits != known {
            db.set_data(Key::Limits(ai), &limits)?;
            drop(db);
            self.account_changed();
        }
        Ok(())
    }

    /// The window that ran out. If its AI only says that there is no more, its figures know.
    pub(super) fn spent(&self, ai: Ai, said: Limit) -> Res<Limit> {
        let known: Vec<Limit> = self.db().data(Key::Limits(ai)).unwrap_or_default();
        let fullest = known.into_iter().filter(|l| l.used >= 99.0 && l.resets_at > now());
        let limit = match said.resets_at {
            // Until all of them are back, there is nothing to work with.
            0 => fullest.max_by_key(|l| l.resets_at).unwrap_or(said),
            _ => said,
        };
        if !limit.kind.is_empty() {
            self.learn_limits(ai, vec![Limit { used: 100.0, ..limit.clone() }])?;
        }
        Ok(limit)
    }
}
