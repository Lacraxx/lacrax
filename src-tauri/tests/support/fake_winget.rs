//! Stands in for winget: it leaves this same program where the real one leaves Claude Code.

use std::{env, fs, path::PathBuf, process::exit, thread::sleep, time::Duration};

/// What it brought has no session until somebody signs in: this file, next to it, says so.
pub(crate) const SIGNED_OUT: &str = "signed-out";

pub(crate) fn run(args: &[String]) {
    assert_eq!((args[1].as_str(), args[2].as_str()), ("install", "--id"));
    assert!(args.iter().any(|a| a == "--disable-interactivity"), "nobody is there to answer");
    let data = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap());
    // Long enough to see that it is at it.
    sleep(Duration::from_secs(2));
    if data.join("offline").exists() {
        println!("No connection");
        exit(1);
    }
    let folder = data.join("Microsoft/WinGet/Packages").join(format!("{}_test", args[3]));
    fs::create_dir_all(&folder).unwrap();
    fs::copy(env::current_exe().unwrap(), folder.join("claude.exe")).unwrap();
    fs::write(folder.join(SIGNED_OUT), "").unwrap();
}
