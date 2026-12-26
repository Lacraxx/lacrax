//! An agent as the person reads it, and what of it acts by itself, which they approve.

use super::{Files, HOOKS, INSTRUCTIONS, SERVERS};
use crate::claude::pieces::{Doc, Piece, PieceKind, hooks_in, servers_in, written};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What acts by itself, whole and always written the same: what the person approves.
pub fn acts_alone(files: &Files) -> String {
    // A program that nobody opens never runs on its own.
    if !files.contains_key(HOOKS) && !files.contains_key(SERVERS) {
        return String::new();
    }
    let own = files.iter().filter(|(path, _)| {
        path.starts_with("hooks/") || path.starts_with("scripts/") || *path == SERVERS
    });
    let own: BTreeMap<_, _> = own.collect();
    json!(own).to_string()
}

/// What it is made of, as the person reads it.
pub fn pieces(files: &Files, off: &[String]) -> Vec<Piece> {
    let mut all = Vec::new();
    for (path, text) in files {
        if path == INSTRUCTIONS {
            let whole = written(PieceKind::Instructions, path, "", "");
            all.push(Piece { text: text.clone(), ..whole });
        } else if let Some(name) =
            path.strip_prefix("skills/").and_then(|p| p.strip_suffix("/SKILL.md"))
        {
            let folder = format!("skills/{name}/");
            let docs = files.iter().filter(|(p, _)| p.starts_with(&folder) && *p != path);
            let docs = docs.map(|(p, text)| Doc { path: p.clone(), text: text.clone() }).collect();
            all.push(Piece { docs, ..written(PieceKind::Skill, path, name, text) });
        } else if let Some(name) = path.strip_prefix("agents/").and_then(|p| p.strip_suffix(".md"))
        {
            all.push(written(PieceKind::Helper, path, name, text));
        }
    }
    let json = |path: &str| serde_json::from_str::<Value>(files.get(path)?).ok();
    // What a hook opens is read next to it: that is what the person approves.
    let programs = files.iter().filter(|(path, _)| {
        *path != HOOKS && (path.starts_with("hooks/") || path.starts_with("scripts/"))
    });
    let programs: Vec<_> =
        programs.map(|(p, text)| Doc { path: p.clone(), text: text.clone() }).collect();
    let named = |text: &str| {
        let is_named = |d: &&Doc| text.contains(&*d.path);
        programs.iter().filter(is_named).cloned().collect()
    };
    all.extend(json(HOOKS).iter().flat_map(|v| hooks_in(HOOKS, v)).map(|hook| {
        let is_on = !off.contains(&hook.hook);
        Piece { docs: named(&hook.text), is_on, ..hook }
    }));
    all.extend(
        json(SERVERS)
            .iter()
            .flat_map(|v| servers_in(SERVERS, v, true))
            .map(|server| Piece { docs: named(&server.text), ..server }),
    );
    // One that nobody names can still be opened by another: it is seen with the first.
    let is_told = |doc: &Doc| all.iter().any(|piece| piece.docs.contains(doc));
    let loose: Vec<_> = programs.iter().filter(|doc| !is_told(doc)).cloned().collect();
    let acts = |piece: &&mut Piece| matches!(piece.kind, PieceKind::Hook | PieceKind::Server);
    if let Some(piece) = all.iter_mut().find(acts) {
        piece.docs.extend(loose);
    }
    all.sort_by_key(|piece| piece.kind);
    all
}

/// The same without the hooks that the person turned off.
pub fn without(files: &Files, off: &[String]) -> Files {
    let mut files = files.clone();
    let Some(mut all) = files.get(HOOKS).and_then(|t| serde_json::from_str::<Value>(t).ok()) else {
        return files;
    };
    for (event, groups) in all["hooks"].as_object_mut().into_iter().flatten() {
        for group in groups.as_array_mut().into_iter().flatten() {
            let matcher = group["matcher"].clone();
            let is_on = |hook: &Value| {
                let alone =
                    json!({"hooks": {event.clone(): [{"matcher": matcher, "hooks": [hook]}]}});
                hooks_in(HOOKS, &alone).iter().all(|h| !off.contains(&h.hook))
            };
            if let Some(hooks) = group["hooks"].as_array_mut() {
                hooks.retain(is_on);
            }
        }
    }
    files.insert(HOOKS.into(), all.to_string());
    files
}
