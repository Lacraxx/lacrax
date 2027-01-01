//! The process of a turn, which outlives Lacrax: how it opens, is known again and stops.

use super::Run;
#[cfg(unix)]
use crate::common::{own_session, see_off};
use std::{
    fs::{File, OpenOptions},
    io,
    iter::successors,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

pub struct Launch<'a> {
    pub run: &'a Run,
    pub folder: &'a Path,
    pub session: &'a str,
    pub is_new: bool,
    /// Another conversation, which begins with that one up to here. Empty: it goes on with it.
    pub forks_at: &'a str,
    pub model: &'a str,
    pub effort: &'a str,
    pub permissions: &'a str,
    pub seconds: u64,
    /// What it is told besides the instruction of the person.
    pub rules: &'a str,
    /// The folder of the agent that does it. Without it, it is the AI as it comes.
    pub plugin: Option<&'a Path>,
    /// What the person gave it: it reads there without asking, and only that.
    pub reads: &'a [PathBuf],
    /// The files with their keys, by their path in the folder. It asks before it touches them.
    pub keys: &'a [String],
    /// It has no tools, and whatever it asked for would be denied.
    pub only_answers: bool,
    /// Near this many tokens it sums up the conversation by itself. With 0, where its AI does it.
    pub compact_at: u64,
    /// It only sums it up now, and does nothing else.
    pub compacts: bool,
}

/// The three files of a turn: what it reads, what it says and what fails.
pub fn write_to_files(c: &mut Command, run: &Run) -> io::Result<()> {
    let append_to = |path: PathBuf| OpenOptions::new().create(true).append(true).open(path);
    c.stdin(Stdio::from(File::open(run.instruction())?))
        .stdout(Stdio::from(append_to(run.events())?))
        .stderr(Stdio::from(append_to(run.errors())?));
    Ok(())
}

/// Its pid and start time.
pub fn open(c: &mut Command) -> io::Result<(u32, u64)> {
    #[cfg(unix)]
    let c = own_session(c);
    let child = c.spawn()?;
    let pid = child.id();
    let since = since(pid);
    #[cfg(unix)]
    see_off(child);
    Ok((pid, since))
}

/// In seconds. One that ended and that nobody has seen off yet does not count.
#[cfg(not(target_os = "linux"))]
fn started_at(pid: u32) -> Option<u64> {
    let (mut s, pid) = (System::new().ok()?, Pid::from_u32(pid));
    s.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    let p = s.process(pid).filter(|p| p.status() != sysinfo::ProcessStatus::Zombie);
    p.map(|p| p.start_time())
}

/// In ticks since the machine started: an hour would change each time the clock is put right.
#[cfg(target_os = "linux")]
fn started_at(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // "4321 (name) S ...": the name can have anything, also a ")". What follows is in proc(5).
    let mut fields = stat.rsplit_once(") ")?.1.split(' ');
    let is_over = matches!(fields.next()?, "Z" | "X");
    fields.nth(18)?.parse().ok().filter(|_| !is_over)
}

/// When a process of our own began, to know it again.
pub(crate) fn since(pid: u32) -> u64 {
    started_at(pid).unwrap_or(0)
}

/// Compares the start time too: pids are used again.
pub fn is_alive(pid: u32, since: u64) -> bool {
    pid != 0 && started_at(pid) == Some(since)
}

/// With everything it opened.
pub fn stop(pid: u32, since: u64) {
    leave(pid, since, &[]);
}

/// The same, but these of its children go on, each with everything that it opened.
pub fn leave(pid: u32, since: u64, kept: &[(u32, u64)]) {
    if is_alive(pid, since) {
        let kept: Vec<_> = kept.iter().filter(|(pid, since)| is_alive(*pid, *since)).collect();
        let kept: Vec<_> = kept.into_iter().map(|(pid, _)| Pid::from_u32(*pid)).collect();
        #[cfg(windows)]
        stop_family(pid, since, &kept);
        #[cfg(unix)]
        stop_family(pid, &kept);
    }
}

/// What a process opened nearest to that moment, in milliseconds, and when it began.
pub fn child_since(pid: u32, moment: i64, taken: &[u32]) -> Option<(u32, u64)> {
    /// Its AI says it a few milliseconds after it began, or before.
    const NEAR: i64 = 1500;
    let mut s = System::new().ok()?;
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let mut level = vec![Pid::from_u32(pid)];
    // By levels: what it opens itself comes before what those open. One with a `.cmd` has one more.
    for _ in 0..3 {
        let all = s.processes().values();
        let below: Vec<_> =
            all.filter(|p| p.parent().is_some_and(|of| level.contains(&of))).collect();
        let free = below.iter().filter(|p| !taken.contains(&p.pid().as_u32()));
        let nearest = free.map(|p| ((began_at(p) - moment).abs(), p.pid().as_u32())).min();
        if let Some((_, child)) = nearest.filter(|(apart, _)| *apart <= NEAR) {
            return Some((child, since(child)));
        }
        level = below.iter().map(|p| p.pid()).filter(|p| !taken.contains(&p.as_u32())).collect();
    }
    None
}

/// In milliseconds: several that begin one after another are told apart by them.
#[cfg(windows)]
fn began_at(p: &sysinfo::Process) -> i64 {
    use windows::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    /// From 1601, where Windows begins to count, to 1970.
    const TO_1970: i64 = 11_644_473_600_000;
    let mut times = [FILETIME::default(); 4];
    let [began, ended, kernel, user] = &mut times;
    // SAFETY: the handle is only of this function, which closes it, and the four places are ours.
    let is_known = unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p.pid().as_u32()).is_ok_and(
            |process| {
                let known = GetProcessTimes(process, began, ended, kernel, user).is_ok();
                let _ = CloseHandle(process);
                known
            },
        )
    };
    if !is_known {
        return p.start_time() as i64 * 1000;
    }
    let count = (i64::from(began.dwHighDateTime) << 32) | i64::from(began.dwLowDateTime);
    count / 10_000 - TO_1970
}

/// The list of processes loses up to a second of it, and up to another one of when Linux started.
#[cfg(target_os = "linux")]
fn began_at(p: &sysinfo::Process) -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |x| x.as_millis() as i64);
    let up = std::fs::read_to_string("/proc/uptime").ok();
    let up = up.and_then(|x| x.split(' ').next()?.parse::<f64>().ok());
    // SAFETY: it only asks for a number of this machine.
    let in_a_second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    match (up, started_at(p.pid().as_u32())) {
        (Some(up), Some(ticks)) => now - ((up - ticks as f64 / in_a_second) * 1000.0) as i64,
        _ => p.start_time() as i64 * 1000,
    }
}

#[cfg(all(unix, not(target_os = "linux")))]
fn began_at(p: &sysinfo::Process) -> i64 {
    p.start_time() as i64 * 1000
}

/// Who opened another one ends first: if its command ends, a shell goes on with its line.
fn generation(s: &System, pid: Pid, is_family: impl Fn(&Pid) -> bool) -> usize {
    let parent = |pid: &Pid| s.process(*pid)?.parent().filter(&is_family);
    // With an end: a pid that is used again could name its own child.
    successors(Some(pid), parent).take(100).count()
}

/// Its children and those of each one, also of one that is gone: they go on naming it.
#[cfg(windows)]
fn stop_family(pid: u32, since: u64, kept: &[Pid]) {
    use std::{collections::HashMap, thread::sleep, time::Duration};
    // With when each one began: a pid is used again, and somebody older can name it too.
    let mut family = HashMap::from([(Pid::from_u32(pid), since)]);
    // More than once: `taskkill /T` looks only once, and what opens right after that goes on.
    for _ in 0..50 {
        let Ok(mut s) = System::new() else { return };
        s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let mut known = 0;
        while known < family.len() {
            known = family.len();
            for (pid, p) in s.processes() {
                let parent = p.parent().and_then(|of| family.get(&of));
                let is_of_it = parent.is_some_and(|since| p.start_time() >= *since);
                if is_of_it && !kept.contains(pid) {
                    family.entry(*pid).or_insert(p.start_time());
                }
            }
        }
        let is_left =
            |pid: &Pid, since: u64| s.process(*pid).is_some_and(|p| p.start_time() == since);
        let mut left: Vec<_> = family.iter().filter(|(pid, since)| is_left(pid, **since)).collect();
        if left.is_empty() {
            return;
        }
        left.sort_by_key(|(pid, _)| generation(&s, **pid, |of| family.contains_key(of)));
        for (pid, _) in left {
            end(pid.as_u32());
        }
        sleep(Duration::from_millis(10));
    }
}

/// Only that one, and at once: opening `taskkill` for it takes longer than all the rest.
#[cfg(windows)]
fn end(pid: u32) {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess},
    };
    // SAFETY: the handle is only of this function, which closes it. One it cannot open stays.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(process, 1);
            let _ = CloseHandle(process);
        }
    }
}

/// Its children, those of each one, and who was left in its session when their parent ended.
#[cfg(unix)]
fn stop_family(pid: u32, kept: &[Pid]) {
    use std::{collections::HashSet, thread::sleep, time::Duration};
    use sysinfo::ProcessStatus;
    let mut family = HashSet::from([Pid::from_u32(pid)]);
    // More than once: whoever is not stopped yet can open another one, and nobody ends at once.
    for _ in 0..200 {
        let Ok(mut s) = System::new() else { return };
        s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        // Theirs are in the same session: first whose they are.
        let parent = |pid: &Pid| s.process(*pid)?.parent();
        let goes_on =
            |pid: &Pid| successors(Some(*pid), parent).take(100).any(|x| kept.contains(&x));
        let mut known = 0;
        while known < family.len() {
            known = family.len();
            for (pid, p) in s.processes() {
                let of = [p.parent(), p.session_id()];
                if of.iter().flatten().any(|id| family.contains(id)) && !goes_on(pid) {
                    family.insert(*pid);
                }
            }
        }
        let is_over = |p: &sysinfo::Process| p.status() == ProcessStatus::Zombie;
        let mut left: Vec<_> = family.iter().filter_map(|id| s.process(*id)).collect();
        if left.iter().all(|p| is_over(p)) {
            return;
        }
        left.sort_by_key(|p| generation(&s, p.pid(), |of| family.contains(of)));
        for p in left {
            p.kill();
        }
        sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests_of_a_line {
    use super::*;
    use crate::common::TestFolder;
    use std::{
        fs,
        thread::sleep,
        time::{Duration, Instant},
    };

    /// Many lines at once, each one with something that waits and what goes after it.
    #[cfg(windows)]
    fn many_lines(folder: &Path) -> Command {
        let line = "@echo.>began%1\r\n@ping -n 60 127.0.0.1 >nul & echo.>next%1\r\n";
        fs::write(folder.join("line.cmd"), line).unwrap();
        let mut c = Command::new("cmd.exe");
        let each = "(for /l %i in (1,1,20) do @start /b cmd /d /c .\\line.cmd %i)";
        c.args(["/d", "/c", &format!("{each} & ping -n 60 127.0.0.1 >nul")]);
        crate::common::no_window(&mut c);
        c
    }

    #[cfg(unix)]
    fn many_lines(folder: &Path) -> Command {
        fs::write(folder.join("line"), "echo > began$1; sleep 60; echo > next$1").unwrap();
        let mut c = Command::new("sh");
        c.args(["-c", "for i in $(seq 20); do sh line $i & done; wait"]);
        c
    }

    fn how_many(folder: &Path, name: &str) -> usize {
        (1..=20).filter(|i| folder.join(format!("{name}{i}")).exists()).count()
    }

    #[test]
    fn stopping_a_line_of_commands_never_begins_the_next_one() {
        let went_on = [(); 3].map(|()| {
            let folder = TestFolder::new();
            let mut c = many_lines(&folder);
            c.current_dir(&*folder);
            c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            let (pid, since) = open(&mut c).unwrap();
            let start = Instant::now();
            while how_many(&folder, "began") < 20 && start.elapsed() < Duration::from_secs(20) {
                sleep(Duration::from_millis(10));
            }
            // What each one waits for opens right after.
            sleep(Duration::from_millis(200));
            stop(pid, since);
            assert_eq!(how_many(&folder, "began"), 20);
            how_many(&folder, "next")
        });
        assert_eq!(went_on, [0; 3], "in each round, they went on with the rest of their line");
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::common::TestFolder;
    #[cfg(target_os = "linux")]
    use std::time::{SystemTime, UNIX_EPOCH};
    use std::{
        fs,
        thread::sleep,
        time::{Duration, Instant},
    };

    fn until(what: &str, check: impl Fn() -> bool) {
        let start = Instant::now();
        while !check() {
            assert!(start.elapsed() < Duration::from_secs(20), "{what} never happened");
            sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn one_that_ends_is_not_taken_for_alive_nor_stays_behind() {
        let (pid, since) = open(Command::new("sleep").arg("0.2")).unwrap();
        assert!(is_alive(pid, since));
        assert!(!is_alive(pid, since + 1), "another one with its pid");
        until("its end", || !is_alive(pid, since));
        // SAFETY: a signal 0 only asks whether there is somebody to get it.
        until("its farewell", || unsafe { libc::kill(pid as i32, 0) } == -1);
    }

    /// By whole seconds, a server was not found next to the moment that its AI says.
    #[test]
    #[cfg(target_os = "linux")]
    fn when_one_began_is_known_to_the_hundredth() {
        let now = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
        for _ in 0..4 {
            // Each one in another part of its second.
            sleep(Duration::from_millis(350));
            let before = now();
            let (pid, since) = open(Command::new("sleep").arg("60")).unwrap();
            let after = now();
            let mut s = System::new().unwrap();
            s.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), true);
            let began = began_at(s.process(Pid::from_u32(pid)).unwrap());
            stop(pid, since);
            assert!((before - 50..=after + 50).contains(&began), "{before} {began} {after}");
        }
    }

    #[test]
    fn stopping_one_stops_everything_it_opened() {
        let folder = TestFolder::new();
        // A child, one whose parent is no longer there, and one that left for its own session.
        let script = "sleep 60 & echo $! >> pids
            sh -c 'sleep 60 & echo $! >> pids'
            perl -MPOSIX -e 'POSIX::setsid(); exec \"sleep\", \"60\"' & echo $! >> pids
            wait";
        let mut c = Command::new("sh");
        let (pid, since) = open(c.args(["-c", script]).current_dir(&*folder)).unwrap();
        let pids = || -> Vec<u32> {
            let text = fs::read_to_string(folder.join("pids")).unwrap_or_default();
            text.lines().filter_map(|l| l.parse().ok()).collect()
        };
        until("its family", || pids().len() == 3);
        // SAFETY: it only asks which session a process is in.
        let session = |pid: u32| unsafe { libc::getsid(pid as i32) } as u32;
        // What closes the terminal of Lacrax does not reach it: it has a session of its own.
        assert_eq!(session(pid), pid);
        until("the one that leaves", || session(pids()[2]) == pids()[2]);
        stop(pid, since);
        assert!(!is_alive(pid, since));
        for pid in pids() {
            assert_eq!(started_at(pid), None, "{pid} goes on without anybody who knows it");
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::common::no_window;
    use std::{thread::sleep, time::Duration};
    use sysinfo::{ProcessRefreshKind, UpdateKind};

    /// How many go on with that word in their command. None stays after asking.
    fn left_with(mark: &str) -> usize {
        let mut s = System::new().unwrap();
        let how = ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always);
        s.refresh_processes_specifics(ProcessesToUpdate::All, true, how);
        let is_it = |p: &&sysinfo::Process| p.cmd().iter().any(|word| word == mark);
        let left: Vec<_> = s.processes().values().filter(is_it).collect();
        for p in &left {
            p.kill();
        }
        left.len()
    }

    #[test]
    fn stopping_one_stops_also_what_it_opens_right_then() {
        let mut left = Vec::new();
        for round in 0..6 {
            // It goes on opening them, one each few hundredths of a second, until it is stopped.
            let mark = format!("{}", 7000 + round);
            let each = format!("start /b ping -n {mark} 127.0.0.1 >nul & ping -n 1 127.0.0.1 >nul");
            let mut c = Command::new("cmd.exe");
            c.args(["/d", "/c", &format!("for /l %i in (1,1,500) do @({each})")]);
            c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            let (pid, since) = open(no_window(&mut c)).unwrap();
            sleep(Duration::from_millis(400 + 15 * round));
            assert!(is_alive(pid, since), "it had ended by itself");
            stop(pid, since);
            assert!(!is_alive(pid, since));
            left.push(left_with(&mark));
        }
        assert_eq!(left, [0; 6], "in each round, they went on without anybody");
    }
}
