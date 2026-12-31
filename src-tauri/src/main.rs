#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Claude runs `lacrax permission <folder> <seconds>` each time it needs a permission.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "permission") {
        return lacrax_lib::claude::permissions::hook(args.get(2), args.get(3));
    }
    // After each round of actions, `lacrax told <folder>`: what the person wrote meanwhile.
    if args.get(1).is_some_and(|a| a == "told") {
        return lacrax_lib::claude::told::hook(args.get(2));
    }
    // And after each command, `lacrax took <folder>`: how long it was.
    if args.get(1).is_some_and(|a| a == "took") {
        return lacrax_lib::claude::took::hook(args.get(2));
    }
    // And Lacrax, `lacrax codex <folder>` for each turn of Codex: it stays when the window closes.
    if args.get(1).is_some_and(|a| a == "codex") {
        return lacrax_lib::codex::run(args.get(2));
    }
    // The checks of a task, `lacrax check <folder>`: they stay too.
    if args.get(1).is_some_and(|a| a == "check") {
        return lacrax_lib::engine::run_checks(args.get(2));
    }
    // What the person says is written down apart, `lacrax voice <folder>`: if it falls, only that.
    if args.get(1).is_some_and(|a| a == "voice") {
        return lacrax_lib::voice::run(&args[2..]);
    }
    lacrax_lib::run();
}
