//! With whose account each AI works, and what is left of its plan.

use super::{Engine, chats::clean};
use crate::{
    ai::{self, Account, Ai, AiKind, Finish, Limit, Profile},
    common::{Reason, Res, lock, now, winget},
    db::{Key, NamedAccount, Task},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// As each AI last said it.
#[derive(Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AiAccount {
    pub ai: Ai,
    /// What the person calls it. Empty while it is the only one of its AI.
    pub name: String,
    pub account: Option<Account>,
    pub limits: Vec<Limit>,
}

/// In letters. It goes next to the name of its AI, in a button.
const LONGEST: usize = 24;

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

/// "ana@shop.example" is "Shop" and, with another one of there, "ana".
fn names_in(email: &str) -> Vec<String> {
    let Some((who, place)) = email.split_once('@') else { return Vec::new() };
    let mut parts: Vec<_> = place.split('.').collect();
    parts.pop();
    // As in "shop.com.pe".
    if parts.len() > 1 && parts.last().is_some_and(|p| p.len() < 4) {
        parts.pop();
    }
    let place = parts.pop().unwrap_or_default();
    let place =
        place.chars().enumerate().map(|(i, c)| if i == 0 { c.to_ascii_uppercase() } else { c });
    let names = [place.collect(), who.to_owned(), email.to_owned()];
    let short = names.map(|name: String| name.chars().take(LONGEST).collect::<String>());
    short.into_iter().filter(|name| !name.is_empty()).collect()
}

impl Engine {
    /// Where the program of an AI keeps an account that it does not open by itself.
    fn account_folder(&self, ai: Ai) -> PathBuf {
        self.home.join("accounts").join(ai.to_string())
    }

    /// Its program, and how it is opened with that account.
    pub fn profile(&self, ai: Ai) -> Res<Profile> {
        let settings = {
            let db = self.db();
            if db.everyone().iter().all(|(one, _)| *one != ai) {
                return Err(Reason::AccountGone.into());
            }
            db.settings()
        };
        let path = ai.locate(match ai.kind {
            AiKind::Claude => &settings.claude,
            AiKind::Codex => &settings.codex,
        })?;
        Ok(Profile { path, home: (ai.account > 1).then(|| self.account_folder(ai)) })
    }

    /// Another account of that AI, without a session yet. The one that was alone needs a name too.
    pub fn add_account(&self, kind: AiKind) -> Res<Ai> {
        let unnamed =
            |ai: Ai| NamedAccount { ai, name: String::new(), email: String::new(), is_gone: false };
        let own = Ai { kind, account: 1 };
        let ai = {
            let db = self.db();
            let mut named = db.named_accounts();
            if named.iter().all(|n| n.ai != own) {
                named.push(unnamed(own));
            }
            // The number of one that is gone stays its own: there are conversations that name it.
            let of_it = named.iter().map(|n| n.ai).filter(|ai| ai.kind == kind);
            let ai = Ai { account: of_it.map(|ai| ai.account).max().unwrap_or(1) + 1, ..own };
            fs::create_dir_all(self.account_folder(ai))
                .map_err(|e| Reason::AccountNotAdded.with(e))?;
            named.push(unnamed(ai));
            db.set_data(Key::Accounts, &named)?;
            ai
        };
        self.name_by_email(kind)?;
        self.account_changed();
        Ok(ai)
    }

    /// Those of that AI that nobody has named, or not since somebody else signed in to them.
    fn name_by_email(&self, kind: AiKind) -> Res<()> {
        let db = self.db();
        let mut named = db.named_accounts();
        let is_own = |n: &NamedAccount| n.ai.kind == kind && !n.is_gone;
        if named.iter().filter(|n| is_own(n)).count() < 2 {
            return Ok(());
        }
        for i in 0..named.len() {
            let NamedAccount { ai, name, email, .. } = &named[i];
            let account: Option<Account> = db.data(Key::Account(*ai));
            let Some(now) = account.filter(|a| a.signed_in && !a.email.is_empty()) else {
                continue;
            };
            let is_another = !email.is_empty() && *email != now.email;
            if name.is_empty() || is_another {
                let others = || named.iter().filter(|n| is_own(n) && n.ai != *ai);
                let is_free =
                    |name: &String| others().all(|n| n.name.to_lowercase() != name.to_lowercase());
                let name = names_in(&now.email).into_iter().find(is_free);
                named[i].name = name.unwrap_or_default();
            }
            named[i].email = now.email;
        }
        db.set_data(Key::Accounts, &named)
    }

    pub fn rename_account(&self, ai: Ai, name: &str) -> Res<()> {
        let name = clean(name);
        if name.is_empty() {
            return Ok(());
        }
        {
            let db = self.db();
            let mut named = db.named_accounts();
            let own = named.iter_mut().find(|n| n.ai == ai && !n.is_gone);
            let own = own.ok_or(Reason::AccountGone)?;
            let account: Option<Account> = db.data(Key::Account(ai));
            (own.name, own.email) = (name, account.map(|a| a.email).unwrap_or_default());
            db.set_data(Key::Accounts, &named)?;
        }
        self.account_changed();
        Ok(())
    }

    /// Its session and what its program keeps of it here. What was said with it stays in Lacrax.
    pub fn remove_account(&self, ai: Ai) -> Res<()> {
        if ai.account == 1 {
            return Err(Reason::AccountInUse.into());
        }
        self.is_account_free(ai)?;
        // Whoever signed in to it later would leave its session where nobody knows of it.
        self.stop_signing_in(ai);
        self.close_session(ai)?;
        let gone = self.gone().map_err(|e| Reason::AccountNotRemoved.with(e))?;
        {
            let _creating = lock(&self.creating);
            let _step = self.lock_step();
            self.is_account_free(ai)?;
            // Those that stay for what they left running still have its folder open.
            self.leave_all(|t| t.ai == ai)?;
            let folder = self.account_folder(ai);
            self.throw(&folder, &gone).map_err(|e| Reason::AccountNotRemoved.with(e.detail))?;
            self.db().forget_account(ai)?;
        }
        self.empty(&gone);
        self.account_changed();
        self.tasks_changed();
        Ok(())
    }

    /// It may be kept out of its folder: only its program knows how to close it.
    fn close_session(&self, ai: Ai) -> Res<()> {
        let account: Option<Account> = self.db().data(Key::Account(ai));
        let closed = self.profile(ai).and_then(|p| ai.sign_out(&p));
        let Some(account) = account.filter(|a| a.signed_in) else {
            // As far as anybody knows there is none, and then not closing it is no failure.
            return Ok(());
        };
        closed.map_err(|e| match e.reason {
            Reason::ClaudeError | Reason::CodexError => Reason::AccountNotRemoved.with(e.detail),
            _ => e,
        })?;
        // If what comes next fails, the next time there is no session to close.
        self.db().set_data(Key::Account(ai), &Account { signed_in: false, ..account })
    }

    /// Nobody is at work with it, nor about to.
    fn is_account_free(&self, ai: Ai) -> Res<()> {
        let db = self.db();
        let is_used = |t: &Task| t.ai == ai && (t.status.is_open() || t.is_compacting);
        let is_taken =
            db.tasks()?.iter().any(is_used) || db.agents()?.iter().any(|a| a.builder == Some(ai));
        if is_taken { Err(Reason::AccountInUse.into()) } else { Ok(()) }
    }

    /// Asks an AI for the account, its models and what is left of the plan.
    pub fn refresh_account(&self, ai: Ai) -> Res<()> {
        let program = self.profile(ai)?;
        let (mut account, limits) = ai.account(&program, &self.home)?;
        // The person chose another one meanwhile, and that one may be of somebody else.
        if self.profile(ai)?.path != program.path {
            return Ok(());
        }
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
        self.name_by_email(ai.kind)?;
        self.account_changed();
        if is_back {
            self.retry_signed_out(ai);
        }
        Ok(())
    }

    pub fn update_program(&self, ai: Ai) -> Res<()> {
        let program = self.profile(ai)?;
        if !winget::brought(&program.path) {
            return ai.update(&program, &self.home);
        }
        // To the program itself, what winget brought is always up to date.
        let winget = winget::locate().ok_or(Reason::InstallerMissing)?;
        winget::run(&winget, "upgrade", ai.package(), &[], drop)
    }

    /// Brings its program, which takes a minute or so, and says if it already has a session.
    pub fn install_program(&self, ai: Ai) -> Res<bool> {
        self.install_with(&winget::locate().ok_or(Reason::InstallerMissing)?, ai)
    }

    pub fn install_with(&self, winget: &Path, ai: Ai) -> Res<bool> {
        self.bring(winget, ai.package(), &[], |brought| self.has_session(ai, brought))
    }

    /// Of one that winget has just brought. That it is here counts more than what winget says.
    fn has_session(&self, ai: Ai, brought: Res<()>) -> Res<bool> {
        if let Err(e) = self.profile(ai) {
            return Err(brought.err().unwrap_or(e));
        }
        let is_known = self.refresh_account(ai).is_ok();
        let account: Option<Account> = self.db().data(Key::Account(ai));
        Ok(is_known && account.is_some_and(|a| a.signed_in))
    }

    pub fn stop_installing(&self, ai: Ai) {
        self.stop_bringing(ai.package());
    }

    /// In a window of its own, and it waits until that closes. False: here nobody can tell.
    pub fn sign_in(&self, ai: Ai) -> Res<bool> {
        let window = ai.sign_in(&self.profile(ai)?)?;
        {
            let db = self.db();
            if db.data(Key::Session(ai)) == Some(Session::Ended) {
                db.set_data(Key::Session(ai), &Session::Opening)?;
            }
        }
        let Some(mut window) = window else { return Ok(false) };
        let pid = window.id();
        lock(&self.signing).push((ai, pid, ai::since(pid)));
        let has_closed = window.wait().is_ok();
        let mut signing = lock(&self.signing);
        // Whoever takes that account out takes this too: its folder is about to go.
        let is_wanted = signing.iter().any(|(_, own, _)| *own == pid);
        signing.retain(|(_, own, _)| *own != pid);
        Ok(has_closed && is_wanted)
    }

    /// Its windows, closed by whoever takes that account out before signing in to it.
    fn stop_signing_in(&self, ai: Ai) {
        let own: Vec<_> = lock(&self.signing).extract_if(.., |(of, ..)| *of == ai).collect();
        for (_, pid, since) in own {
            ai::stop(pid, since);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_is_named_by_where_its_email_is_from() {
        for (email, expected) in [
            ("ana@shop.example", "Shop ana ana@shop.example"),
            ("ana.rios@gmail.com", "Gmail ana.rios ana.rios@gmail.com"),
            ("ana@shop.com.pe", "Shop ana ana@shop.com.pe"),
            ("ana@mail.shop.com", "Shop ana ana@mail.shop.com"),
            ("ana@localhost", "ana ana@localhost"),
            ("", ""),
        ] {
            assert_eq!(names_in(email).join(" "), expected, "{email}");
        }
        assert_eq!(names_in("a@the-longest-name-of-a-company.com")[0], "The-longest-name-of-a-co");
    }

    #[test]
    fn one_that_was_named_before_its_email_was_kept_is_still_there() {
        let kept =
            r#"[{"ai":"claude","name":"Work"},{"ai":"claude-2","name":"Home","is_gone":true}]"#;
        let named: Vec<NamedAccount> = serde_json::from_str(kept).unwrap();
        let read = named.iter().map(|n| (n.name.as_str(), n.email.as_str(), n.is_gone));
        assert_eq!(read.collect::<Vec<_>>(), [("Work", "", false), ("Home", "", true)]);
    }
}
