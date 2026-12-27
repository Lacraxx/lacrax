//! `lacrax check <run>`: runs the checks of a task one after the other, also without Lacrax.

use crate::{
    ai::{self, Run},
    common::{Reason, Res, no_window, now, write_whole},
    db::{Step, StepState},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

/// Nobody may be looking: one that never ends, or that never stops talking, is cut.
const LONGEST: Duration = Duration::from_secs(3600);
const MOST_SAID: u64 = 100 * 1024 * 1024;

/// What is left on disk for it.
#[derive(Serialize, Deserialize)]
struct Job {
    folder: PathBuf,
    steps: Vec<Step>,
}

/// It goes on when the window closes. Its pid and start time.
pub(super) fn open(helper: &Path, run: &Run, folder: &Path, steps: &[Step]) -> Res<(u32, u64)> {
    let failed = |e: io::Error| Reason::TaskNotPrepared.with(e);
    fs::create_dir_all(run.folder()).map_err(failed)?;
    let job = Job { folder: folder.into(), steps: steps.into() };
    write_whole(&run.job(), json!(job).to_string().as_bytes())?;
    let mut c = Command::new(helper);
    no_window(&mut c).arg("check").arg(run.folder()).current_dir(folder);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    ai::open(&mut c).map_err(failed)
}

/// How far it has come, as it last said it.
pub(super) fn steps_of(run: &Run) -> Option<Vec<Step>> {
    serde_json::from_slice(&fs::read(run.steps()).ok()?).ok()
}

/// Entry point.
pub fn run_checks(run: Option<&String>) {
    let Some(run) = run.map(Run::new) else { return };
    let job = fs::read(run.job()).ok().and_then(|job| serde_json::from_slice::<Job>(&job).ok());
    if let Some(Job { folder, mut steps }) = job {
        run_all(&run, &folder, &mut steps);
    }
}

fn run_all(run: &Run, folder: &Path, steps: &mut [Step]) {
    // If it cannot be said now, the next time says it all again.
    let tell = |steps: &[Step]| write_whole(&run.steps(), json!(steps).to_string().as_bytes());
    for i in 0..steps.len() {
        steps[i].state = StepState::Running;
        steps[i].started_at = now();
        let _ = tell(steps);
        let since = Instant::now();
        let state = run_one(&steps[i].command, folder, &run.output(i));
        steps[i].state = state.unwrap_or(StepState::Unfinished);
        steps[i].seconds = since.elapsed().as_secs() as u32;
        let _ = tell(steps);
        if steps[i].is_once && steps[i].state != StepState::Passed {
            // Without the copy ready, the rest would fail for a reason that is not the work.
            return;
        }
    }
}

fn run_one(command: &str, folder: &Path, output: &Path) -> io::Result<StepState> {
    let said = File::create(output)?;
    let mut c = shell(command);
    // Nobody is there to answer it, and what it says is read as plain text.
    c.current_dir(folder).env("CI", "true").env("NO_COLOR", "1");
    c.stdin(Stdio::null()).stdout(said.try_clone()?).stderr(said);
    let mut child = c.spawn()?;
    let since = Instant::now();
    loop {
        if let Some(end) = child.try_wait()? {
            return Ok(if end.success() { StepState::Passed } else { StepState::Failed });
        }
        if since.elapsed() > LONGEST || output.metadata()?.len() > MOST_SAID {
            cut(&mut child);
            return Ok(StepState::Unfinished);
        }
        sleep(Duration::from_millis(50));
    }
}

/// With all that it opened.
fn cut(child: &mut Child) {
    let since = ai::since(child.id());
    ai::stop(child.id(), since);
    let _ = child.kill();
    let _ = child.wait();
}

/// As the person would run it in a terminal, with its `&&`.
#[cfg(windows)]
fn shell(command: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new("cmd.exe");
    // What it opens writes in UTF-8 from there on. With /s, only the outer quotes are of cmd.
    c.raw_arg(format!("/d /s /c \"chcp 65001>nul&{command}\""));
    no_window(&mut c);
    c
}

#[cfg(unix)]
fn shell(command: &str) -> Command {
    let mut c = Command::new("sh");
    c.args(["-c", command]);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::TestFolder;

    fn step(command: &str, is_once: bool) -> Step {
        Step { command: command.into(), is_once, ..Default::default() }
    }

    fn after(folder: &TestFolder, mut steps: Vec<Step>) -> (Run, Vec<StepState>) {
        let run = Run::new(folder.join("run"));
        fs::create_dir_all(run.folder()).unwrap();
        run_all(&run, folder, &mut steps);
        assert_eq!(steps_of(&run).unwrap(), steps, "what is on disk is how it ended");
        (run, steps.iter().map(|s| s.state).collect())
    }

    #[test]
    fn each_one_runs_in_the_copy_as_it_is_written_and_says_how_it_went() {
        let folder = TestFolder::new();
        let both = "echo \"a & b\" one> here.txt && echo and && echo two";
        let (run, states) = after(
            &folder,
            vec![step(both, false), step("exit 3", false), step("nobody-has-this", false)],
        );
        assert_eq!(states, [StepState::Passed, StepState::Failed, StepState::Failed]);
        assert!(fs::read_to_string(folder.join("here.txt")).unwrap().contains("a & b"));
        let said = fs::read_to_string(run.output(0)).unwrap();
        assert_eq!(said.split_whitespace().collect::<Vec<_>>(), ["and", "two"]);
        assert!(fs::read_to_string(run.output(2)).unwrap().contains("nobody-has-this"));
    }

    #[test]
    fn with_the_copy_not_ready_the_rest_do_not_begin() {
        let folder = TestFolder::new();
        let (_, states) = after(&folder, vec![step("exit 1", true), step("exit 0", false)]);
        assert_eq!(states, [StepState::Failed, StepState::Waiting]);
        let (_, states) = after(&folder, vec![step("exit 0", true), step("exit 0", false)]);
        assert_eq!(states, [StepState::Passed; 2]);
    }
}
