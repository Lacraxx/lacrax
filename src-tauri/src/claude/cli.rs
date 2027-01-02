//! Finds, launches and stops the `claude` installed on this machine.

use super::plugin;
use crate::{
    ai::{self, FEWEST, Launch, Profile, RULES, Run, leaving, permissions::FREE, reads::Place},
    common::{Program, Reason, Res, drop_variables, find, no_window, winget},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Child, Command},
};

const PROGRAM: Program = Program {
    missing: Reason::ClaudeMissing,
    moved: Reason::ClaudeMoved,
    not_opened: Reason::ClaudeNotOpened,
    silent: Reason::ClaudeSilent,
    version_at: 0,
};
/// How winget calls it.
pub(crate) const PACKAGE: &str = "Anthropic.ClaudeCode";
const NAMES: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };

pub fn locate(chosen: &str) -> Res<PathBuf> {
    PROGRAM.locate(chosen, || {
        let own = std::env::home_dir().map(|h| h.join(".local/bin"));
        find(NAMES, own.into_iter().chain(winget::places(PACKAGE)))
    })
}

/// A key that the person has there is of the first account, and would win over any session.
fn signs_in(variable: &str) -> bool {
    let all = ["ANTHROPIC_", "CLAUDE_CODE_OAUTH_", "CLAUDE_CODE_USE_"];
    all.iter().any(|start| variable.starts_with(start))
}

pub fn command(claude: &Profile) -> Command {
    let mut c = Command::new(&claude.path);
    no_window(&mut c);
    // Out of a session, they are how the person has set it up.
    if std::env::var_os("CLAUDECODE").is_some() {
        drop_variables(&mut c, |n| n.starts_with("CLAUDE") || n.starts_with("ANTHROPIC"));
    }
    if let Some(home) = &claude.home {
        drop_variables(&mut c, signs_in);
        c.env("CLAUDE_CONFIG_DIR", home);
    }
    c
}

/// A whole folder, as the rules of Claude Code write it: "Read(//c/Users/ana/brand/**)".
fn rule(tool: &str, folder: &Path) -> String {
    let path = folder.to_string_lossy().replace('\\', "/");
    let path = path.strip_prefix("//?/").unwrap_or(&path).trim_matches('/');
    let path = match path.split_once(':') {
        Some((disk, rest)) if disk.len() == 1 => format!("{}{rest}", disk.to_lowercase()),
        _ => path.to_owned(),
    };
    // Otherwise it would be a pattern, that also takes in the folder next to it.
    let path = ['[', '*', '?'].iter().fold(path, |p, c| p.replace(*c, &format!("\\{c}")));
    format!("{tool}(//{path}/**)")
}

/// By the name that the person gave and by the real one, if there is a link in between.
fn rules(tool: &str, folders: &[PathBuf]) -> Vec<String> {
    let both = |p: &PathBuf| [Some(rule(tool, p)), p.canonicalize().ok().map(|p| rule(tool, &p))];
    let mut all: Vec<_> = folders.iter().flat_map(both).flatten().collect();
    all.dedup();
    all
}

/// With no tools it cannot open them: they go inside of the message.
fn with_images(run: &Run) -> io::Result<Option<File>> {
    let images = run.images();
    if images.is_empty() {
        return Ok(None);
    }
    let text = fs::read_to_string(run.instruction())?;
    let mut content = vec![json!({"type": "text", "text": text})];
    for path in images {
        let is_jpg = path.extension().is_some_and(|ext| ext == "jpg");
        let ext = path.extension().unwrap_or_default().to_string_lossy();
        let mime = format!("image/{}", if is_jpg { "jpeg" } else { &ext });
        let data = BASE64_STANDARD.encode(fs::read(&path)?);
        let source = json!({"type": "base64", "media_type": mime, "data": data});
        content.push(json!({"type": "image", "source": source}));
    }
    let message = json!({"type": "user", "message": {"role": "user", "content": content}});
    let file = run.message();
    fs::write(&file, format!("{message}\n"))?;
    File::open(file).map(Some)
}

/// One file, and not what is in it: "Edit(//c/shop/.env)".
fn rule_of_file(tool: &str, file: &Path) -> String {
    rule(tool, file).replace("/**)", ")")
}

/// Any command that names a file. "process.env" does not name ".env".
fn naming_file(path: &str) -> impl Iterator<Item = String> {
    let name = path.rsplit('/').next().unwrap_or(path).to_owned();
    [" ", "/", "\\", "\"", "'", ">", "="].into_iter().map(move |before| format!("*{before}{name}*"))
}

/// Any command that names it: a rule for its files does not see what a "sed" does.
fn naming(folder: &Path) -> [String; 2] {
    let path = folder.to_string_lossy().replace('\\', "/");
    let path = path.strip_prefix("//?/").unwrap_or(&path).trim_matches('/');
    // Without its disk, which each shell writes in its own way: "C:/" or "/c/".
    let path = path.split_once(":/").map_or(path, |(_, rest)| rest);
    [path.to_owned(), path.replace('/', "\\")].map(|path| format!("*{path}*"))
}

/// What it asks for however alone it works, but in the mode that asks for nothing.
fn asks(l: &Launch) -> Vec<String> {
    if l.permissions == FREE {
        return Vec::new();
    }
    // What the person gave is only to be read, whatever their own settings allow.
    let folders = l.reads.iter().filter(|p| !l.run.is_kept(p));
    let folders = folders.flat_map(|p| [Some(p.clone()), p.canonicalize().ok()]).flatten();
    let mut commands: Vec<_> = folders.flat_map(|p| naming(&p)).collect();
    commands.dedup();
    let of_a_shell = |c: String| ["Bash", "PowerShell"].map(|shell| format!("{shell}({c})"));
    // There is no other copy of the keys: going back would not bring them.
    let of_keys = l.keys.iter().flat_map(|path| naming_file(path));
    let commands = commands.into_iter().chain(of_keys).chain(leaving::patterns());
    let keys = l.keys.iter().map(|path| rule_of_file("Edit", &l.folder.join(path)));
    rules("Edit", l.reads).into_iter().chain(keys).chain(commands.flat_map(of_a_shell)).collect()
}

/// Its hooks, which are this same program, what it reads without asking and what it always asks.
fn settings(program: &Path, l: &Launch) -> Value {
    if l.only_answers {
        return json!({"disableAllHooks": true});
    }
    let [program, run] = [program, l.run.folder()].map(|p| p.to_string_lossy().replace('\\', "/"));
    let hook = format!("\"{program}\" permission \"{run}\" {}", l.seconds);
    let told = format!("\"{program}\" told \"{run}\"");
    let took = format!("\"{program}\" took \"{run}\"");
    // Only what it runs: opening a program after each file that it reads would slow it down.
    let took = json!([{"matcher": "Bash|PowerShell", "hooks": [
        {"type": "command", "command": took, "timeout": 10}
    ]}]);
    json!({
        "hooks": {
            "PermissionRequest": [{"matcher": "*", "hooks": [
                // Leaves room for Lacrax to deny before Claude cuts the hook off.
                {"type": "command", "command": hook, "timeout": l.seconds + 60}
            ]}],
            "PostToolUse": took,
            // A command that ends with an error is told apart.
            "PostToolUseFailure": took,
            "PostToolBatch": [{"hooks": [{"type": "command", "command": told, "timeout": 10}]}],
        },
        "permissions": {"allow": rules("Read", l.reads), "ask": asks(l)},
        // A commit is of the person who asks for it: it is signed only if the project does that.
        "attribution": {"commit": "", "pr": ""},
    })
}

pub fn launch(claude: &Profile, program: &Path, l: &Launch) -> Res<(u32, u64)> {
    let failed = |e: std::io::Error| Reason::TaskNotPrepared.with(e);
    fs::create_dir_all(l.run.permissions()).map_err(failed)?;
    fs::write(l.run.settings(), settings(program, l).to_string()).map_err(failed)?;
    let skills = l.plugin.and_then(plugin::skills);
    let place = Place::new(l.folder, l.reads.iter().chain(&skills));
    fs::write(l.run.place(), json!(place).to_string()).map_err(failed)?;

    let mut c = command(claude);
    c.args(["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"])
        .args(["--permission-mode", l.permissions, "--settings"])
        .arg(l.run.settings());
    if l.rules == RULES {
        c.args(["--append-system-prompt", RULES]);
    } else {
        // What a person wrote can be longer than what fits in a command line.
        let rules = l.run.rules();
        fs::write(&rules, l.rules).map_err(failed)?;
        c.arg("--append-system-prompt-file").arg(rules);
    }
    if !l.only_answers {
        // The list of its work, which the newest models do not have unless they are told.
        c.env("CLAUDE_CODE_ENABLE_TODO_TOOLS", "1");
    }
    if l.compact_at > 0 {
        c.args(["--autocompact", &l.compact_at.max(FEWEST).to_string()]);
    }
    if l.compacts {
        fs::write(l.run.instruction(), "/compact").map_err(failed)?;
    }
    if l.only_answers {
        // It is told everything it needs each time: there is no conversation to go back to.
        c.args(["--tools", "", "--strict-mcp-config", "--no-session-persistence"]);
    } else {
        c.args([if l.is_new { "--session-id" } else { "--resume" }, l.session]);
        if !l.forks_at.is_empty() {
            c.args(["--resume-session-at", l.forks_at, "--fork-session"]);
        }
    }
    if let Some(folder) = l.plugin {
        c.arg("--plugin-dir").arg(folder);
        // Its skills open their documents. What acts by itself stays out of what it can touch.
        c.args(skills.iter().flat_map(|folder| ["--add-dir".as_ref(), folder.as_os_str()]));
    }
    if !l.model.is_empty() {
        c.args(["--model", l.model]);
    }
    if !l.effort.is_empty() {
        c.args(["--effort", l.effort]);
    }
    ai::write_to_files(c.current_dir(l.folder), l.run).map_err(failed)?;
    if l.only_answers
        && let Some(message) = with_images(l.run).map_err(failed)?
    {
        c.args(["--input-format", "stream-json"]).stdin(message);
    }
    ai::open(&mut c).map_err(|e| Reason::ClaudeNotOpened.with(e))
}

pub fn version(claude: &Profile) -> Res<String> {
    PROGRAM.version(&mut command(claude))
}

pub fn sign_in(claude: &Profile) -> Res<Option<Child>> {
    PROGRAM.sign_in(command(claude).args(["auth", "login"]))
}

/// What it has of that account on this computer, wherever it keeps it. It is asked to forget it.
pub fn sign_out(claude: &Profile) -> Res<()> {
    PROGRAM.ask(command(claude).args(["auth", "logout"]), Reason::ClaudeError)
}

/// It brings its own new versions, but not when it only works for others, as it does for Lacrax.
pub fn update(claude: &Profile, folder: &Path) -> Res<()> {
    PROGRAM.ask(command(claude).arg("update").current_dir(folder), Reason::ClaudeNotUpdated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_account_is_opened_in_its_folder_and_with_no_key_of_the_first_one() {
        let envs = |home: Option<&str>| {
            let c = command(&Profile { path: "claude".into(), home: home.map(Into::into) });
            let own = c.get_envs().find(|(name, _)| *name == "CLAUDE_CONFIG_DIR");
            own.and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
        };
        assert_eq!(envs(Some("accounts/claude-2")).as_deref(), Some("accounts/claude-2"));
        assert_eq!(envs(None), None, "the first one is as the person has it");
        for name in ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN", "CLAUDE_CODE_USE_BEDROCK"] {
            assert!(signs_in(name), "{name}");
        }
        // How it works on this computer is the same for all of them.
        assert!(!signs_in("CLAUDE_CODE_GIT_BASH_PATH"));
    }

    #[test]
    fn a_command_that_names_a_folder_is_known_with_either_bar_and_any_disk() {
        for (folder, expected) in [
            (
                r"C:\Users\ana\brand (2026)",
                [r"*Users/ana/brand (2026)*", r"*Users\ana\brand (2026)*"],
            ),
            (r"\\?\D:\brand", ["*brand*", "*brand*"]),
            ("/home/ana/brand/", ["*home/ana/brand*", r"*home\ana\brand*"]),
        ] {
            assert_eq!(naming(Path::new(folder)), expected);
        }
    }

    #[test]
    fn the_keys_are_asked_for_by_their_file_and_by_any_command_that_names_it() {
        let rule = rule_of_file("Edit", Path::new(r"C:\shop\api\.env.local"));
        assert_eq!(rule, "Edit(//c/shop/api/.env.local)");
        let all: Vec<_> = naming_file("api/.env.local").collect();
        assert!(all.contains(&"* .env.local*".to_owned()) && all.contains(&"*/.env.local*".into()));
        assert!(!all.contains(&"*.env.local*".to_owned()), "it would ask for process.env");
    }

    #[test]
    fn a_folder_that_was_given_is_named_whole_in_its_rule() {
        for (folder, expected) in [
            (r"C:\Users\ana\brand (2026)", "Read(//c/Users/ana/brand (2026)/**)"),
            (r"\\?\D:\", "Read(//d/**)"),
            ("/home/ana/brand/", "Read(//home/ana/brand/**)"),
            (r"C:\site\[id]", r"Read(//c/site/\[id]/**)"),
            ("/home/ana/a*", r"Read(//home/ana/a\*/**)"),
        ] {
            assert_eq!(rule("Read", Path::new(folder)), expected);
        }
    }
}
