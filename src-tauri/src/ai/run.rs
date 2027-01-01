//! The folder of a turn, where Lacrax, its agent and the programs between them leave their files.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Each file has its name only here. An agent that was at work before an update goes on with them.
#[derive(Clone, Debug)]
pub struct Run(PathBuf);

impl Run {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }

    /// The one of a turn, by its id, in the folder of Lacrax.
    pub fn of(home: &Path, turn: &str) -> Self {
        Self(home.join("runs").join(turn))
    }

    /// Something that Lacrax keeps with a turn, and not a folder of the person.
    pub(crate) fn is_kept(&self, path: &Path) -> bool {
        self.folder().parent().is_some_and(|turns| path.starts_with(turns))
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    /// What its AI is asked for.
    pub fn instruction(&self) -> PathBuf {
        self.0.join("instruction.txt")
    }

    /// What its AI says, an event in each line.
    pub fn events(&self) -> PathBuf {
        self.0.join("events.jsonl")
    }

    /// What it says when something fails.
    pub fn errors(&self) -> PathBuf {
        self.0.join("err.log")
    }

    /// It is there once the turn is over: nobody waits for an answer after it.
    pub fn done(&self) -> PathBuf {
        self.0.join("done")
    }

    /// The images that the person gave: 1.png, 2.jpg...
    pub fn attachments(&self) -> PathBuf {
        self.0.join("attachments")
    }

    /// Those images, as the person put them: 1.png, 2.png and 10.png.
    pub(crate) fn images(&self) -> Vec<PathBuf> {
        let all = fs::read_dir(self.attachments()).into_iter().flatten().flatten();
        let mut images: Vec<_> = all.map(|e| e.path()).collect();
        images.sort_by_key(|p| p.file_stem().and_then(|n| n.to_str()?.parse::<u32>().ok()));
        images
    }

    /// The files that the person gave, as they were then.
    pub fn files(&self) -> PathBuf {
        self.0.join("files")
    }

    /// What it left in a copy where git does not look, while that is put aside.
    pub fn apart(&self) -> PathBuf {
        self.0.join("apart")
    }

    /// Each permission that it asked for, next to its answer.
    pub fn permissions(&self) -> PathBuf {
        self.0.join("permissions")
    }

    /// What the person wrote while it worked.
    pub fn said(&self) -> PathBuf {
        self.0.join("said")
    }

    /// It is there if what was said before was too long for the AI that came to answer here.
    pub fn cut(&self) -> PathBuf {
        self.0.join("cut")
    }

    /// How long each command took, a line for each.
    pub fn took(&self) -> PathBuf {
        self.0.join("took.jsonl")
    }

    /// The settings that Claude Code takes for this turn: they name the program that serves it.
    pub fn settings(&self) -> PathBuf {
        self.0.join("settings.json")
    }

    /// What its agent is told, when it is too long for a command line.
    pub fn rules(&self) -> PathBuf {
        self.0.join("rules.md")
    }

    /// The instruction with its images inside, for a Claude that has no tools to open them.
    pub fn message(&self) -> PathBuf {
        self.0.join("message.json")
    }

    /// Where Claude Code can look without asking: its hook reads it for each permission.
    pub(crate) fn place(&self) -> PathBuf {
        self.0.join("place.json")
    }

    /// What `lacrax codex` needs to know of its turn, or `lacrax check` of what it runs.
    pub fn job(&self) -> PathBuf {
        self.0.join("job.json")
    }

    /// How far the checks of a task have come.
    pub fn steps(&self) -> PathBuf {
        self.0.join("steps.json")
    }

    /// What one of those checks said, by its place among them.
    pub fn output(&self, step: usize) -> PathBuf {
        self.0.join(format!("{step}.log"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_of_before_an_update_finds_every_file_where_it_was() {
        let run = Run::of(Path::new("home"), "a-turn");
        let all = [
            run.instruction(),
            run.events(),
            run.errors(),
            run.done(),
            run.attachments(),
            run.files(),
            run.permissions(),
            run.said(),
            run.took(),
            run.settings(),
            run.rules(),
            run.message(),
            run.job(),
            run.steps(),
            run.output(1),
        ];
        let names = "instruction.txt events.jsonl err.log done attachments files permissions said \
                     took.jsonl settings.json rules.md message.json job.json steps.json 1.log";
        let expected = names.split(' ').map(|name| Path::new("home/runs/a-turn").join(name));
        assert!(all.iter().eq(expected.collect::<Vec<_>>().iter()), "{all:?}");
    }
}
