//! An agent as the person reads it, with what acts by itself: they approve it, or turn it off.

use super::{Files, HOOKS, INSTRUCTIONS, SERVERS, is_of_its_hooks};
use crate::claude::pieces::{Doc, Piece, PieceKind, hook, hooks_in, servers_in, written};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// What acts by itself, whole and always written the same: what the person approves.
pub fn acts_alone(files: &Files) -> String {
    // A program that nobody opens never runs on its own.
    if !files.contains_key(HOOKS) && !files.contains_key(SERVERS) {
        return String::new();
    }
    let own: BTreeMap<_, _> =
        files.iter().filter(|(path, _)| is_of_its_hooks(path) || *path == SERVERS).collect();
    json!(own).to_string()
}

/// What it is made of, as the person reads it.
pub fn pieces(files: &Files, off: &[String]) -> Vec<Piece> {
    let mut all = texts(files);
    all.extend(what_acts(files, off));
    all.sort_by_key(|piece| piece.kind);
    all
}

/// What is only read: its instructions, its skills and its helpers.
fn texts(files: &Files) -> Vec<Piece> {
    let mut all = Vec::new();
    for (path, text) in files {
        if path == INSTRUCTIONS {
            let whole = Piece::new(PieceKind::Instructions, String::new(), path);
            all.push(Piece { text: text.clone(), ..whole });
        } else if let Some(name) =
            path.strip_prefix("skills/").and_then(|p| p.strip_suffix("/SKILL.md"))
        {
            let folder = format!("skills/{name}/");
            let docs = docs(files, |p| p.starts_with(&folder) && p != path);
            all.push(Piece { docs, ..written(PieceKind::Skill, path, name, text) });
        } else if let Some(name) = path.strip_prefix("agents/").and_then(|p| p.strip_suffix(".md"))
        {
            all.push(written(PieceKind::Helper, path, name, text));
        }
    }
    all
}

fn docs(files: &Files, is_one: impl Fn(&str) -> bool) -> Vec<Doc> {
    let own = files.iter().filter(|(path, _)| is_one(path));
    own.map(|(path, text)| Doc { path: path.clone(), text: text.clone() }).collect()
}

/// Its hooks and its servers, each next to what it opens: that is what the person approves.
fn what_acts(files: &Files, off: &[String]) -> Vec<Piece> {
    let json = |path: &str| -> Value {
        files.get(path).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default()
    };
    let programs = docs(files, |p| p != HOOKS && is_of_its_hooks(p));
    let named = |text: &str| {
        let is_named = |d: &&Doc| text.contains(&*d.path);
        programs.iter().filter(is_named).cloned().collect()
    };
    let mut all = hooks_in(HOOKS, &json(HOOKS));
    all.iter_mut().for_each(|hook| hook.is_on = !off.contains(&hook.hook));
    all.extend(servers_in(SERVERS, &json(SERVERS), true));
    all.iter_mut().for_each(|piece| piece.docs = named(&piece.text));
    // One that nobody names can still be opened by another: it is seen with the first.
    let is_told = |doc: &Doc| all.iter().any(|piece| piece.docs.contains(doc));
    let loose: Vec<_> = programs.iter().filter(|doc| !is_told(doc)).cloned().collect();
    if let Some(piece) = all.first_mut() {
        piece.docs.extend(loose);
    }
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
            if let Some(hooks) = group["hooks"].as_array_mut() {
                hooks.retain(|h| !off.contains(&hook(HOOKS, event, &matcher, h).hook));
            }
        }
    }
    files.insert(HOOKS.into(), all.to_string());
    files
}
