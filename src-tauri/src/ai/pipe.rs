//! The program of an AI that stays open, and hears and answers: one JSON message per line.

use crate::common::lock;
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

/// The longest wait for an answer that needs no person.
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);

/// Several threads can speak to it: each one that waits for a permission.
#[derive(Clone)]
pub(crate) struct Input(Arc<Mutex<Option<ChildStdin>>>);

impl Input {
    pub(crate) fn say(&self, message: &Value) {
        if let Some(input) = lock(&self.0).as_mut() {
            // If it has just left, whoever reads its answers finds out.
            let _ = writeln!(input, "{message}");
        }
    }

    /// Nobody will tell it anything else, and it leaves on its own.
    pub(crate) fn close(&self) {
        lock(&self.0).take();
    }
}

pub(crate) struct Pipe {
    child: Child,
    pub input: Input,
    told: Receiver<Value>,
}

impl Pipe {
    pub(crate) fn open(c: &mut Command, errors: Stdio) -> io::Result<Self> {
        let piped = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(errors);
        let mut child = piped.spawn()?;
        let input = Input(Arc::new(Mutex::new(child.stdin.take())));
        let told = hear(child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?);
        Ok(Self { child, input, told })
    }

    /// What it says next, however long it takes. Nothing: it left.
    pub(crate) fn next(&self) -> Option<Value> {
        self.told.recv().ok()
    }

    /// Nothing: it left, or it has been too long.
    pub(crate) fn next_before(&self, end: Instant) -> Option<Value> {
        self.told.recv_timeout(end.saturating_duration_since(Instant::now())).ok()
    }

    /// With nothing else to hear, whether it leaves well before that moment.
    pub(crate) fn ends_well(&mut self, end: Instant) -> bool {
        lock(&self.input.0).take();
        while self.next_before(end).is_some() {}
        while Instant::now() < end {
            match self.child.try_wait() {
                Ok(None) => thread::sleep(Duration::from_millis(20)),
                ended => return ended.is_ok_and(|s| s.is_some_and(|s| s.success())),
            }
        }
        false
    }

    /// Right now: it had nothing in its hands.
    pub(crate) fn cut(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Without its input it leaves on its own, and with it whatever it was running.
    pub(crate) fn let_go(&mut self) {
        lock(&self.input.0).take();
        for _ in 0..50 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
    }
}

/// What it says, message by message. A line that is none of them is left out, whatever it has.
fn hear(said: impl Read + Send + 'static) -> Receiver<Value> {
    let (tell, told) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(said).split(b'\n').map_while(Result::ok) {
            if serde_json::from_slice(&line).is_ok_and(|v: Value| tell.send(v).is_err()) {
                break;
            }
        }
    });
    told
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_is_no_message_does_not_end_the_conversation() {
        let said = b"{\"n\": 1}\r\nWarning: old\n\xff\xfe\n\n{\"n\": 2}\n{\"n\": ";
        let told: Vec<_> = hear(&said[..]).iter().map(|v| v["n"].clone()).collect();
        assert_eq!(told, [1, 2]);
    }
}
