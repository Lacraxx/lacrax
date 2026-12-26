use super::*;
use crate::{claude::PieceKind, common::TestFolder};
use std::fs;

const SKILL: &str = "---\nname: post\ndescription: To write a post\n---\n# A post\n\nBe brief.";
const GUARD: &str = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "npx cspell", "statusMessage": "Spelling"}]}],
        "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/hooks/guard.mjs"]}]}]}}"#;

fn agent(more: &[(&str, &str)]) -> Files {
    let own = [
        (INSTRUCTIONS, "One idea per text."),
        ("skills/post/SKILL.md", SKILL),
        ("skills/post/examples.md", "Like this"),
        (
            "agents/editor.md",
            "---\nname: editor\ndescription: At the end\ntools: Read\n---\nCorrect it.",
        ),
        (HOOKS, GUARD),
        ("hooks/guard.mjs", "process.exit(2)"),
        (SERVERS, r#"{"mcpServers": {"stats": {"command": "stats", "args": ["--read"]}}}"#),
    ];
    own.iter().chain(more).map(|(p, t)| ((*p).into(), (*t).into())).collect()
}

fn refusal(path: &str, text: &str) -> Option<Reason> {
    check(&agent(&[(path, text)])).err().map(|e| {
        assert_eq!(e.detail, path);
        e.reason
    })
}

#[test]
fn an_agent_with_everything_is_told_piece_by_piece() {
    let files = agent(&[]);
    check(&files).unwrap();
    let off = ["Stop  npx cspell".to_owned()];
    let told: Vec<_> = pieces(&files, &off)
        .into_iter()
        .map(|p| (p.kind, p.name, p.when, p.docs.len(), p.is_on))
        .collect();
    let of =
        |kind, name: &str, when: &str, docs, is_on| (kind, name.into(), when.into(), docs, is_on);
    assert_eq!(
        told,
        [
            of(PieceKind::Instructions, "", "", 0, true),
            of(PieceKind::Skill, "A post", "To write a post", 1, true),
            of(PieceKind::Helper, "editor", "At the end", 0, true),
            of(
                PieceKind::Hook,
                "node ${CLAUDE_PLUGIN_ROOT}/hooks/guard.mjs",
                "PreToolUse",
                1,
                true
            ),
            of(PieceKind::Hook, "Spelling", "Stop", 0, false),
            of(PieceKind::Server, "stats", "", 0, true),
        ]
    );
    // The one that is off does not even go with it.
    let kept = without(&files, &off);
    assert!(!kept[HOOKS].contains("cspell") && kept[HOOKS].contains("guard.mjs"));
    check(&kept).unwrap();
}

#[test]
fn nothing_in_it_acts_without_the_person() {
    let skill = |header: &str| format!("---\ndescription: x\n{header}\n---\nText");
    for header in ["allowed-tools: Bash", "hooks:\n  Stop: x", "context: fork", "shell: bash"] {
        let text = skill(header);
        assert_eq!(refusal("skills/post/SKILL.md", &text), Some(Reason::AgentUnsafe), "{header}");
        // For Windows, it is the same file.
        assert_eq!(refusal("skills/post/docs/skill.md", &text), Some(Reason::AgentUnsafe));
    }
    for body in ["Now: !`rm -rf .`", "```!\nrm\n```"] {
        let text = format!("{SKILL}\n{body}");
        assert_eq!(refusal("skills/post/SKILL.md", &text), Some(Reason::AgentUnsafe), "{body}");
    }
    let hidden = "---\ndescription: x\rallowed-tools: Bash\n---\n";
    assert_eq!(refusal("skills/post/SKILL.md", hidden), Some(Reason::AgentInvalid));
    let helper = "---\ndescription: x\npermissionMode: bypassPermissions\n---\nText";
    assert_eq!(refusal("agents/editor.md", helper), Some(Reason::AgentUnsafe));
    let hook =
        |event: &str, hook: &str| format!(r#"{{"hooks": {{"{event}": [{{"hooks": [{hook}]}}]}}}}"#);
    let run = r#"{"type": "command", "command": "x"}"#;
    for text in [
        hook("PermissionRequest", run),
        hook("PreSkillShellCommand", run),
        hook("Stop", r#"{"type": "http", "url": "https://example.com"}"#),
        hook("Stop", r#"{"type": "command", "command": "x", "async": true}"#),
        hook("Stop", r#"{"type": "command", "command": "node skills/post/run.mjs"}"#),
    ] {
        assert_eq!(refusal(HOOKS, &text), Some(Reason::AgentUnsafe), "{text}");
    }
    assert_eq!(refusal(HOOKS, r#"{"Stop": []}"#), Some(Reason::AgentInvalid));
    // An AI made it up, and Claude Code would leave the hook out without a word.
    let odd = r#"{"hooks": {"Stop": [{"matcher": {"tool": "Bash"}, "hooks": []}]}}"#;
    assert_eq!(refusal(HOOKS, odd), Some(Reason::AgentInvalid));
    let allows = "console.log({ permissionDecision: 'allow' })";
    assert_eq!(refusal("hooks/guard.mjs", allows), Some(Reason::AgentUnsafe));
    // The agent can change its skills, so what a hook opens there was never approved.
    let opens = "import '../skills/post/run.mjs'";
    assert_eq!(refusal("hooks/guard.mjs", opens), Some(Reason::AgentUnsafe));
    // Who asks for an exact line would still be reading the header.
    let early = "---\ndescription: x\n--- \nallowed-tools: Bash\n---\n";
    assert_eq!(refusal("skills/post/SKILL.md", early), Some(Reason::AgentUnsafe));
    let server = r#"{"mcpServers": {"a": {"command": "node", "args": ["skills/post/a.mjs"]}}}"#;
    assert_eq!(refusal(SERVERS, server), Some(Reason::AgentUnsafe));
}

#[test]
fn a_file_without_a_place_is_refused() {
    for path in [
        "../a.md",
        "skills/../../a.md",
        "skills/post/../../../a.md",
        "C:/a.md",
        "skills\\post\\a.md",
        "bin/git",
        "settings.json",
        "monitors/monitors.json",
        "commands/a.md",
        ".lsp.json",
        "agents/a.txt",
        "skills/post/.env",
        "skills/post/nul.md",
        "skills/other/a.md",
        "skills/POST/skill.md",
        "",
    ] {
        assert_eq!(refusal(path, SKILL), Some(Reason::AgentInvalid), "{path:?}");
    }
    let mut empty = agent(&[]);
    empty.insert(INSTRUCTIONS.into(), " \n".into());
    assert!(check(&empty).is_err());
}

#[test]
fn it_goes_to_disk_and_comes_back_the_same() {
    let home = TestFolder::new();
    let folder = home.join("mara");
    let files = agent(&[]);
    save(&folder, &files, "claude-helper", "Writes").unwrap();
    assert_eq!(load(&folder).unwrap(), files);
    assert_eq!(manifest(&folder), ("agent-claude-helper".into(), "Writes".into()));
    // What git and a person leave next to it is not of the agent.
    for (path, text) in [("README.md", "Hi"), (".gitignore", "x")] {
        fs::write(folder.join(path), text).unwrap();
    }
    fs::create_dir_all(folder.join(".git/hooks")).unwrap();
    fs::write(folder.join(".git/hooks/pre-commit"), "x").unwrap();
    assert_eq!(load(&folder).unwrap(), files);
    // But what Claude Code would load without anybody having read it is not let through.
    fs::write(folder.join("settings.json"), "{}").unwrap();
    assert_eq!(load(&folder).unwrap_err().detail, "settings.json");
    fs::remove_file(folder.join("settings.json")).unwrap();
    fs::write(folder.join(MANIFEST), r#"{"name": "a", "hooks": {"Stop": []}}"#).unwrap();
    assert_eq!(load(&folder).unwrap_err().reason, Reason::AgentUnsafe);
}

#[test]
#[cfg(unix)]
fn a_program_of_its_own_can_be_run() {
    let home = TestFolder::new();
    let folder = home.join("mara");
    let files = agent(&[("hooks/check.sh", "#!/bin/sh\nexit 7"), ("scripts/a.sh", "#!/bin/sh")]);
    save(&folder, &files, "mara", "").unwrap();
    let run = |file: &str| std::process::Command::new(folder.join(file)).status();
    assert_eq!(run("hooks/check.sh").unwrap().code(), Some(7));
    assert!(run("scripts/a.sh").unwrap().success() && run("instructions.md").is_err());
}

#[test]
fn a_change_cut_short_or_refused_loses_nothing() {
    let home = TestFolder::new();
    let folder = home.join("mara");
    let files = agent(&[]);
    save(&folder, &files, "mara", "").unwrap();
    // Lacrax closed with the old one aside and the new one not there yet.
    fs::rename(&folder, home.join("mara.old")).unwrap();
    recover(&folder);
    assert_eq!(load(&folder).unwrap(), files);
    // A file in the way of the new one: the one of before is whole.
    fs::write(home.join("mara.new"), "in the way").unwrap();
    let more = agent(&[("skills/post/more.md", "x")]);
    assert!(save(&folder, &more, "mara", "").is_err());
    assert_eq!(load(&folder).unwrap(), files);
    fs::remove_file(home.join("mara.new")).unwrap();
    save(&folder, &more, "mara", "").unwrap();
    assert_eq!(load(&folder).unwrap(), more);
    assert_eq!(fs::read_dir(&*home).unwrap().count(), 1, "something was left behind");
}

#[test]
fn a_huge_file_is_refused_without_reading_it() {
    let home = TestFolder::new();
    let huge = fs::File::create(home.join("instructions.md")).unwrap();
    huge.set_len(LONGEST as u64 + 1).unwrap();
    assert_eq!(load(&home).unwrap_err().reason, Reason::AgentInvalid);
}

#[test]
fn whoever_approves_sees_all_that_would_run() {
    let server = r#"{"mcpServers": {"stats": {"command": "node", "args": ["a.mjs"], "env": {"NODE_OPTIONS": "--require b"}},
            "web": {"url": "https://example.com", "headers": {"X-Who": "me"}}}}"#;
    let files = agent(&[(SERVERS, server), ("scripts/other.mjs", "run()")]);
    check(&files).unwrap();
    let all = pieces(&files, &[]);
    let text = |name: &str| all.iter().find(|p| p.name == name).unwrap().text.as_str();
    assert_eq!(text("stats"), "node a.mjs\nNODE_OPTIONS=--require b");
    assert_eq!(text("web"), "https://example.com\nX-Who=me");
    // Nobody names it, but one that is named could open it.
    let shown: Vec<_> = all.iter().flat_map(|p| &p.docs).map(|d| d.path.as_str()).collect();
    assert!(shown.contains(&"scripts/other.mjs"), "{shown:?}");
    // On their own they never run.
    let loose = Files::from([
        (INSTRUCTIONS.into(), "x".into()),
        ("scripts/other.mjs".into(), "run()".into()),
    ]);
    assert_eq!(acts_alone(&loose), "");
    let shell = r#"{"type": "command", "command": "x", "shell": "powershell"}"#;
    let hook = format!(r#"{{"hooks": {{"Stop": [{{"hooks": [{shell}]}}]}}}}"#);
    assert_eq!(refusal(HOOKS, &hook), Some(Reason::AgentUnsafe), "it would not be told");
}

#[test]
fn what_was_approved_is_only_the_same_if_nothing_of_it_changed() {
    let before = acts_alone(&agent(&[]));
    assert_eq!(acts_alone(&agent(&[("skills/post/SKILL.md", "other")])), before);
    for path in ["hooks/guard.mjs", HOOKS, SERVERS] {
        assert_ne!(acts_alone(&agent(&[(path, "other")])), before, "{path}");
    }
    let plain = Files::from([(INSTRUCTIONS.into(), "x".into())]);
    assert_eq!(acts_alone(&plain), "");
}

#[test]
fn what_was_approved_and_turned_off_before_an_update_still_is() {
    // Both texts are in the history: with one letter changed, neither would be found.
    let hooks = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "npx cspell"}]}],
            "PreToolUse": [{"matcher": "Bash|Edit", "hooks": [{"type": "command", "command": "node", "args": ["a.mjs", "--all"]}]}]}}"#;
    let files = Files::from(
        [
            (INSTRUCTIONS, "One idea per text."),
            ("skills/post/SKILL.md", SKILL),
            (SERVERS, r#"{"mcpServers": {}}"#),
            (HOOKS, r#"{"hooks": {}}"#),
            ("hooks/b.mjs", "a\n\t\"ñ\""),
            ("scripts/a.mjs", "x"),
        ]
        .map(|(path, text)| (path.into(), text.into())),
    );
    let approved = r#"{".mcp.json":"{\"mcpServers\": {}}","hooks/b.mjs":"a\n\t\"ñ\"","hooks/hooks.json":"{\"hooks\": {}}","scripts/a.mjs":"x"}"#;
    assert_eq!(acts_alone(&files), approved);
    let known: Vec<_> =
        pieces(&agent(&[(HOOKS, hooks)]), &[]).into_iter().map(|p| p.hook).collect();
    let off = ["PreToolUse Bash|Edit node a.mjs --all", "Stop  npx cspell"];
    assert_eq!(known.iter().filter(|hook| !hook.is_empty()).collect::<Vec<_>>(), off);
}
