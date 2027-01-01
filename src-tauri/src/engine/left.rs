//! What an agent leaves running when it answers, like a server: its turn ends, and that goes on.

use super::{Engine, watch::Progress};
use crate::{
    ai::{self, said},
    common::{Reason, Res, plain_text},
    db::{Running, Status, Task, Turn},
};
use std::{fs::File, io::Read, time::Duration};

/// Its AI writes down what it said a moment after saying it.
const QUIET: Duration = Duration::from_secs(1);
/// A server says where it is as it begins.
const MOST_TO_READ: u64 = 32 * 1024;

/// Where a server says that it can be seen, without what only a program needs of it.
fn address_in(said: &str) -> Option<String> {
    const HERE: [&str; 5] = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]", "[::]"];
    said.split("://").skip(1).find_map(|after| {
        let port = HERE.iter().find_map(|host| after.strip_prefix(host))?.strip_prefix(':')?;
        let port: String = port.chars().take_while(char::is_ascii_digit).collect();
        (!port.is_empty()).then(|| format!("localhost:{port}"))
    })
}

fn read_address(r: &Running) -> Option<String> {
    let mut said = Vec::new();
    File::open(&r.output).ok()?.take(MOST_TO_READ).read_to_end(&mut said).ok()?;
    address_in(&plain_text(&String::from_utf8_lossy(&said)))
}

impl Engine {
    /// How many times its AI has answered, if it only stays for what it left running.
    pub(super) fn at_rest(&self, t: &Task, turn: &Turn) -> Option<u32> {
        let answers = self.with_reader(t, &turn.id, |l| l.at_rest())?;
        let last = self.run(&turn.id).events().metadata().and_then(|m| m.modified()).ok()?;
        // With a clock that went back, it is not known: it waits for the next round.
        last.elapsed().is_ok_and(|quiet| quiet >= QUIET).then_some(answers)
    }

    /// It has answered: its turn ends, although its AI waits to tell how that ends.
    pub(super) fn rest(&self, t: &Task, turn: Turn, progress: &Progress, answers: u32) -> Res<()> {
        let run = self.run(&turn.id);
        // Out of the folder of a project nobody would see it, nor use it.
        let stays = !t.is_chat() && !self.is_in_copy(t);
        let is_awaited = t.compacts_next || !said::waiting(&run).is_empty();
        if !stays && !is_awaited {
            return self.check_permission(t, &run);
        }
        if !stays {
            ai::stop(turn.pid, turn.started_at);
            // What it did in a copy has to get to the folder first, and that ends it.
            return if t.is_chat() { self.conclude(t, &turn, progress) } else { Ok(()) };
        }
        if is_awaited {
            self.leave(&turn)?;
            return self.conclude(t, &turn, progress);
        }
        self.db().set_rests(&turn.id, answers)?;
        self.conclude(t, &Turn { rests: answers, ..turn }, progress)
    }

    /// The commands that its AI says it has running, with their process. With `step` taken.
    pub(super) fn note_running(&self, t: &Task, turn: &Turn) -> Res<()> {
        let Some(left) = self.with_reader(t, &turn.id, |l| l.new_left()) else { return Ok(()) };
        if t.is_chat() || self.is_in_copy(t) {
            return Ok(());
        }
        let mut known = self.db().running_of(&t.id)?;
        known.retain(|r| r.turn == turn.id);
        for gone in known.iter().filter(|r| left.iter().all(|x| x.id != r.id)) {
            self.db().forget_running(&gone.id)?;
        }
        let mut taken: Vec<_> = known.iter().map(|r| r.pid).collect();
        for new in left {
            let process = match known.iter().find(|r| r.id == new.id) {
                Some(r) if r.output == new.output => continue,
                Some(r) => Some((r.pid, r.started_at)),
                None => ai::child_since(turn.pid, new.since, &taken),
            };
            let Some((pid, started_at)) = process else { continue };
            taken.push(pid);
            let (task, turn) = (t.id.clone(), turn.id.clone());
            self.db().add_running(&Running { task, turn, pid, started_at, ..new })?;
        }
        self.tasks_changed();
        Ok(())
    }

    /// What ended by itself is forgotten, and whoever stays for it may have more to say.
    pub(super) fn check_running(&self) -> Res<()> {
        let resting = self.db().resting()?;
        for (task, turn) in &resting {
            self.guard(&format!("what {task} left running"), || self.check_rest(task, turn));
        }
        let mut is_new = false;
        let all = self.db().running()?;
        for r in &all {
            if !ai::is_alive(r.pid, r.started_at) {
                self.db().forget_running(&r.id)?;
                is_new = true;
            } else if r.address.is_empty()
                && let Some(address) = read_address(r)
            {
                self.db().set_address(&r.id, &address)?;
                is_new = true;
            }
        }
        if is_new {
            self.tasks_changed();
        }
        Ok(())
    }

    fn check_rest(&self, task: &str, turn: &str) -> Res<()> {
        let t = self.db().task(task)?;
        let last = self.db().last_turn(task)?.filter(|x| x.id == turn && !t.status.is_open());
        let Some(turn) = last else { return self.leave_all(|x| x.id == t.id) };
        // Checked before reading: otherwise an ending written in between is lost.
        let live = ai::is_alive(turn.pid, turn.started_at);
        self.progress(&t, &turn.id)?;
        if live {
            self.note_running(&t, &turn)?;
        }
        if self.with_reader(&t, &turn.id, |l| l.answers() != turn.rests) {
            // What it left running has ended, and it goes on with that as with any other turn.
            {
                let db = self.db();
                db.together(|| {
                    db.reopen_turn(&turn.id)?;
                    db.set_status(&t.id, Status::Running, None).map(drop)
                })?;
            }
            self.tasks_changed();
        } else if !live {
            self.end_rest(&turn)?;
        }
        Ok(())
    }

    fn end_rest(&self, turn: &Turn) -> Res<()> {
        self.db().set_rests(&turn.id, 0)?;
        let run = self.run(&turn.id);
        // It ended when it answered: what the person touched after that is theirs.
        let answered = run.events().metadata().and_then(|m| m.modified());
        let done = File::create(run.done()).and_then(|f| f.set_modified(answered?));
        done.map_err(|e| Reason::FileNotSaved.with(e))
    }

    /// Only its AI leaves: what it left running goes on, for the person to stop it.
    fn leave(&self, turn: &Turn) -> Res<()> {
        let all = self.db().running()?;
        let own = all.iter().filter(|r| r.turn == turn.id);
        let kept: Vec<_> = own.map(|r| (r.pid, r.started_at)).collect();
        ai::leave(turn.pid, turn.started_at, &kept);
        self.end_rest(turn)
    }

    /// Those that stay in such tasks, before somebody else acts there. With `step` taken.
    pub(super) fn leave_all(&self, is_of: impl Fn(&Task) -> bool) -> Res<()> {
        let resting = self.db().resting()?;
        for (task, id) in &resting {
            if !is_of(&self.db().task(task)?) {
                continue;
            }
            let turns = self.db().every_turn(task)?;
            turns.iter().filter(|x| x.id == *id).try_for_each(|x| self.leave(x))?;
        }
        Ok(())
    }

    /// The person stops one of them.
    pub fn stop_running(&self, task: &str, id: &str) -> Res<()> {
        let _step = self.lock_step();
        // Whoever stays for it would come back only to say that it ended.
        self.leave_all(|t| t.id == task)?;
        let all = self.db().running_of(task)?;
        self.stop_these(all.iter().filter(|r| r.id == id))
    }

    /// All that a task left running. With `step` taken.
    pub(super) fn stop_running_of(&self, task: &str) -> Res<()> {
        self.leave_all(|t| t.id == task)?;
        let all = self.db().running_of(task)?;
        self.stop_these(all.iter())
    }

    /// Lacrax is closing for good, and nobody else could stop it.
    pub(super) fn stop_all_running(&self) -> Res<()> {
        self.leave_all(|_| true)?;
        let all = self.db().running()?;
        self.stop_these(all.iter())
    }

    fn stop_these<'a>(&self, all: impl Iterator<Item = &'a Running>) -> Res<()> {
        for r in all {
            ai::stop(r.pid, r.started_at);
            self.db().forget_running(&r.id)?;
        }
        self.tasks_changed();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_known_by_where_it_says_that_it_is() {
        let at = |said: &str| address_in(&plain_text(said));
        let vite = "  VITE v8  ready in 412 ms\n\n  \u{1b}[32m➜\u{1b}[39m  Local:   \u{1b}[36mhttp://localhost:\u{1b}[1m5173\u{1b}[22m/\u{1b}[39m\n";
        assert_eq!(at(vite).as_deref(), Some("localhost:5173"));
        assert_eq!(at("Serving on http://0.0.0.0:8000 ...").as_deref(), Some("localhost:8000"));
        assert_eq!(at("http://[::1]:3000/").as_deref(), Some("localhost:3000"));
        // One that is not here, or that says no port, is no place to go to.
        assert_eq!(at("see https://vite.dev/config:80 and http://localhost/"), None);
        assert_eq!(at("http://localhost.example.com:80"), None);
    }
}
