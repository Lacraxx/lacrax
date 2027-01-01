//! What it takes to hear: an engine and a model, which come once and are checked on arrival.

use crate::common::{Reason, Res, free_room, no_window, plain_text};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::sleep,
    time::Duration,
};

/// Another engine or another model goes in another folder: the one that works stays until then.
const EDITION: &str = "1";

struct Part {
    name: &'static str,
    from: &'static str,
    size: u64,
    /// The SHA-256 of the file: whatever else came is thrown away.
    print: &'static str,
}

/// transcribe.cpp 0.6.0, MIT, as its authors publish it.
const ENGINE: Part = Part {
    name: "engine.tar.gz",
    from: "https://github.com/handy-computer/transcribe.cpp/releases/download/v0.6.0/transcribe-native-0.6.0-windows-x86_64-cpu-vulkan.tar.gz",
    size: 18_044_508,
    print: "d30604227513b5b6545544940806379b5d4e2349efd47265d4db6611cdab453f",
};
/// Nemotron Labs Unified ASR 0.6B, of NVIDIA, OpenMDW-1.1. The one that understood Spanish best.
const MODEL: Part = Part {
    name: "model.gguf",
    from: "https://huggingface.co/handy-computer/nemotron-labs-unified-asr-0.6b-gguf/resolve/b4e9896606dea32ab54d35ad8751e54864fb1af2/nemotron-labs-unified-asr-0.6b-Q4_K_M.gguf",
    size: 485_229_440,
    print: "60135c7fea8cfcce6df60da3edfc2de7cd372238b6dc32f8308d1e1b78eb3e21",
};

/// Where both are, or will be.
#[derive(Clone, Debug)]
pub(super) struct Place(PathBuf);

impl Place {
    /// Inside of the folder of Lacrax.
    pub(super) fn in_home(home: &Path) -> Self {
        Self(home.join("voice").join(EDITION))
    }
    pub(super) fn at(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }
    pub(super) fn folder(&self) -> &Path {
        &self.0
    }
    pub(super) fn engine(&self) -> PathBuf {
        self.0.join("engine")
    }
    pub(super) fn model(&self) -> PathBuf {
        self.0.join(MODEL.name)
    }
    /// Each one gets its name once it is whole and checked.
    pub(super) fn is_ready(&self) -> bool {
        self.engine().is_dir() && self.model().is_file()
    }
    /// Its graphics card did not get on with the engine: from then on, only the processor.
    pub(super) fn is_plain(&self) -> bool {
        self.0.join("plain").exists()
    }
    pub(super) fn go_plain(&self) {
        let _ = fs::write(self.0.join("plain"), "");
        let _ = fs::remove_file(self.0.join("speed"));
    }
    /// How long each step takes on this computer, in seconds. Nothing: nobody has tried it yet.
    pub(super) fn speed(&self) -> Option<f32> {
        fs::read_to_string(self.0.join("speed")).ok()?.parse().ok()
    }
    pub(super) fn keep_speed(&self, took: f32) {
        let _ = fs::write(self.0.join("speed"), took.to_string());
    }

    /// From 0 to 1, how much of it is here.
    pub(super) fn share(&self) -> f64 {
        let weighs = |name: &str| fs::metadata(self.0.join(name)).map_or(0, |m| m.len());
        let has = |p: &Part, is_whole: bool| {
            if is_whole { p.size } else { weighs(&format!("{}.part", p.name)).min(p.size) }
        };
        let here = has(&ENGINE, self.engine().is_dir()) + has(&MODEL, self.model().is_file());
        here as f64 / (ENGINE.size + MODEL.size) as f64
    }

    /// Whatever is missing. `step` hears from it a few times each second, and can say to leave it.
    pub(super) fn bring(&self, step: &dyn Fn() -> bool) -> Res<()> {
        self.bring_from(&ENGINE, &MODEL, "=https", step)
    }

    fn bring_from(
        &self,
        engine: &Part,
        model: &Part,
        by: &str,
        step: &dyn Fn() -> bool,
    ) -> Res<()> {
        let failed = |e: io::Error| Reason::VoiceNotBrought.with(e);
        fs::create_dir_all(&self.0).map_err(failed)?;
        // Unpacked, the engine takes three times what it weighs.
        let needs = engine.size * 4 + model.size;
        if !self.is_ready() && free_room(&self.0).is_some_and(|free| free < needs) {
            return Err(Reason::VoiceNoRoom.with(needs / 1_000_000));
        }
        if !self.engine().is_dir() {
            let packed = self.fetch(engine, by, step)?;
            let half = self.0.join("engine.half");
            let _ = fs::remove_dir_all(&half);
            fs::create_dir_all(&half).map_err(failed)?;
            let mut tar = of_windows("tar");
            tar.arg("-xzf").arg(&packed).arg("-C").arg(&half).arg("--strip-components=1");
            run(&mut tar, step)?;
            fs::rename(&half, self.engine()).map_err(failed)?;
            let _ = fs::remove_file(packed);
        }
        if !self.model().is_file() {
            let came = self.fetch(model, by, step)?;
            fs::rename(came, self.model()).map_err(failed)?;
        }
        self.forget_the_rest();
        Ok(())
    }

    /// It goes on from where it was left, and is only good if it is the very same file.
    fn fetch(&self, part: &Part, by: &str, step: &dyn Fn() -> bool) -> Res<PathBuf> {
        let half = self.0.join(format!("{}.part", part.name));
        let weighs = || fs::metadata(&half).map_or(0, |m| m.len());
        if weighs() < part.size {
            let mut curl = of_windows("curl");
            curl.args(["--fail", "--location", "--silent", "--show-error"])
                .args(["--proto", by, "--proto-redir", by])
                .args(["--connect-timeout", "20", "--speed-limit", "1", "--speed-time", "60"])
                .args(["--retry", "3", "--continue-at", "-", "--output"])
                .arg(&half)
                .args(["--", part.from]);
            run(&mut curl, step)?;
        }
        if print_of(&half)? != part.print {
            let _ = fs::remove_file(&half);
            return Err(Reason::VoiceNotBrought.with(part.name));
        }
        Ok(half)
    }

    /// Those of another edition of Lacrax: with this one here, nobody uses them.
    fn forget_the_rest(&self) {
        let all = self.0.parent().and_then(|p| fs::read_dir(p).ok()).into_iter().flatten();
        for other in all.flatten().filter(|d| d.path() != self.0) {
            let _ = fs::remove_dir_all(other.path());
        }
    }
}

/// One of the programs that come with Windows, and no other with its name.
fn of_windows(name: &str) -> Command {
    let system = std::env::var_os("SystemRoot").map(|r| Path::new(&r).join("System32").join(name));
    let mut c = Command::new(system.filter(|_| cfg!(windows)).unwrap_or_else(|| name.into()));
    no_window(&mut c);
    c
}

/// Until it ends, or whoever asked for it says to leave it.
fn run(c: &mut Command, step: &dyn Fn() -> bool) -> Res<()> {
    let failed = |e: io::Error| Reason::VoiceNotBrought.with(e);
    let mut child = c
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    while child.try_wait().map_err(failed)?.is_none() {
        if !step() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Reason::StoppedByPerson.into());
        }
        sleep(Duration::from_millis(200));
    }
    let done = child.wait_with_output().map_err(failed)?;
    if done.status.success() {
        return Ok(());
    }
    let said = plain_text(&String::from_utf8_lossy(&done.stderr));
    Err(Reason::VoiceNotBrought.with(said.trim().lines().last().unwrap_or_default()))
}

/// Its SHA-256, by what the system has for that.
fn print_of(file: &Path) -> Res<String> {
    let mut c = if cfg!(windows) {
        let mut c = of_windows("certutil");
        c.arg("-hashfile").arg(file).arg("SHA256");
        c
    } else {
        let mut c = Command::new(if cfg!(target_os = "macos") { "shasum" } else { "sha256sum" });
        c.args(cfg!(target_os = "macos").then_some(["-a", "256"]).into_iter().flatten()).arg(file);
        c
    };
    let told = c.output().map_err(|e| Reason::VoiceNotBrought.with(e))?;
    let is_print = |w: &&str| w.len() == 64 && w.bytes().all(|b| b.is_ascii_hexdigit());
    let told = String::from_utf8_lossy(&told.stdout).into_owned();
    Ok(told.split_whitespace().find(is_print).unwrap_or_default().to_lowercase())
}

#[cfg(test)]
mod tests;
