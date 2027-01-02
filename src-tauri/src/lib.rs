pub mod ai;
pub mod claude;
pub mod codex;
pub mod common;
pub mod db;
mod desktop;
pub mod engine;
pub mod git;
pub mod github;
pub mod voice;

use common::{Problem, Reason, Res};
use db::Key;
use desktop::{closing, commands, menu, notices, tray, update, window};
use engine::{Engine, Event};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};
use tauri::{
    Emitter, Manager,
    webview::{PermissionKind, PermissionResponse},
};
use voice::{News, Voice};

fn forward(app: &tauri::AppHandle, e: Event) {
    let _ = match e {
        Event::Tasks => app.emit("tasks", ()),
        Event::Account => app.emit("account", ()),
        Event::Conversation(id) => app.emit("conversation", id),
        Event::Checks(of) => app.emit("checks", of),
        Event::Trouble(problem) => app.emit("trouble", problem),
        Event::Notice(notice) => {
            let focused =
                app.get_webview_window("main").is_some_and(|v| v.is_focused().unwrap_or(false));
            if focused {
                return;
            }
            // The window writes it, in its language, and asks for it with `notify`.
            app.emit("notice", notice)
        }
        Event::Settled(task) => {
            notices::remove(&app.config().identifier, &task);
            Ok(())
        }
    };
}

/// Why there is no engine: the window opens all the same and explains it.
pub struct StartupProblem(pub Problem);

fn home_of(app: &tauri::App) -> Res<PathBuf> {
    let home: PathBuf = match std::env::var_os("LACRAX_HOME") {
        Some(c) => c.into(),
        None => app.path().home_dir().map_err(|e| Reason::HomeUnavailable.with(e))?.join(".lacrax"),
    };
    Ok(common::make_home(home))
}

/// Apart from the agents: it only writes down what the person says.
fn open_voice(app: &tauri::App, home: &Path) -> Res<Arc<Voice>> {
    let program = std::env::current_exe().map_err(|e| Reason::HomeUnavailable.with(e))?;
    let handle = app.handle().clone();
    let own = std::env::var_os("LACRAX_VOICE").map(PathBuf::from);
    Ok(Voice::new(program, home, own, move |news| {
        let _ = match news {
            News::Info(info) => handle.emit("voice", info),
            News::Heard(heard) => handle.emit("heard", heard),
        };
    }))
}

fn open_engine(app: &tauri::App) -> Res<Arc<Engine>> {
    let unavailable = |e: &dyn std::fmt::Display| Reason::HomeUnavailable.with(e);
    let home = home_of(app)?;
    let program = std::env::current_exe().map_err(|e| unavailable(&e))?;
    // First: the folders of the person are looked at with it. If it is missing, the window says so.
    let _ = git::version();
    let handle = app.handle().clone();
    let engine = Engine::new(home.clone(), program.clone(), move |e| forward(&handle, e))?;
    let id = app.config().identifier.clone();
    thread::spawn(move || notices::introduce(&id, &program, &home));
    Ok(Arc::new(engine))
}

fn start(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let mut theme = String::from("system");
    let mut place = None;
    let mut stays_hidden = false;
    match open_engine(app) {
        Ok(engine) => {
            theme = engine.db().settings().theme;
            place = engine.db().data(Key::Window);
            stays_hidden = update::is_back_hidden(&engine);
            app.manage(engine.clone());
            // What was in use, or half done, when Lacrax closed.
            let left = engine.clone();
            thread::spawn(move || left.settle());
            let checks = engine.clone();
            thread::spawn(move || {
                loop {
                    checks.watch_checks();
                    thread::sleep(Duration::from_millis(400));
                }
            });
            // Each one in its own thread: none of the two keeps the other, nor the agents, waiting.
            for round in [Engine::make_copies, Engine::bring_copies] {
                let copies = engine.clone();
                thread::spawn(move || {
                    loop {
                        round(&copies);
                        thread::sleep(Duration::from_millis(400));
                    }
                });
            }
            thread::spawn(move || {
                loop {
                    engine.tick();
                    thread::sleep(Duration::from_millis(400));
                }
            });
        }
        Err(problem) => {
            app.manage(StartupProblem(problem));
        }
    }
    if let Ok(voice) = home_of(app).and_then(|home| open_voice(app, &home)) {
        voice.get_ready();
        app.manage(voice);
    }
    // Here and not by Tauri ("create": false): it asks for the engine as soon as it opens.
    Ok(window::open(app, &theme, place, stays_hidden, closing::close)?)
}

pub fn run() {
    #[cfg(unix)]
    common::learn_path();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| window::bring_to_front(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::FoundUpdate::default())
        .manage(tray::Tray::default())
        .manage(menu::Menu::default())
        // Only the microphone, and only for the window where the person speaks.
        .on_permission_request(|webview, kind| match kind {
            PermissionKind::Microphone if webview.label() == "main" => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        })
        .setup(|app| start(app))
        .invoke_handler(tauri::generate_handler![
            commands::load_state,
            commands::voice_info,
            commands::prepare_voice,
            commands::listen,
            commands::hear,
            commands::stop_listening,
            commands::forget_listening,
            commands::open_microphone_settings,
            commands::diagnosis,
            commands::program_info,
            commands::refresh_account,
            commands::update_program,
            commands::install_program,
            commands::stop_installing,
            commands::add_account,
            commands::rename_account,
            commands::remove_account,
            commands::git_info,
            commands::install_git,
            commands::stop_installing_git,
            commands::sign_in,
            commands::add_project,
            commands::remove_project,
            commands::rename_project,
            commands::pin,
            commands::project_page,
            commands::project_files,
            commands::project_checks,
            commands::propose_checks,
            commands::stop_proposing,
            commands::save_checks,
            commands::discard_checks,
            commands::check_alone,
            commands::task_checks,
            commands::check_task,
            commands::stop_checks,
            commands::check_output,
            commands::propose_to_avoid,
            commands::stop_to_avoid,
            commands::build_agent,
            commands::bring_agent,
            commands::agent_page,
            commands::tell_agent,
            commands::ask_agent_again,
            commands::stop_agent,
            commands::approve_agent,
            commands::discard_proposal,
            commands::delete_agent,
            commands::duplicate_agent,
            commands::set_agent_options,
            commands::set_agent_look,
            commands::look_at,
            commands::turn_hook,
            commands::open_agent_file,
            commands::open_project_file,
            commands::save_task,
            commands::forget_saved,
            commands::create_task,
            commands::send_message,
            commands::take_back,
            commands::check_rewind,
            commands::rewind_task,
            commands::recover_aside,
            commands::see_task,
            commands::rename_task,
            commands::delete_task,
            commands::open_folder,
            commands::answer_permission,
            commands::stop_task,
            commands::stop_running,
            commands::resume_task,
            commands::wait_for_limit,
            commands::github_info,
            commands::sign_in_github,
            commands::project_repos,
            commands::conversation,
            commands::context,
            commands::compact_task,
            commands::set_compact_at,
            commands::pictures,
            commands::list_changes,
            commands::file_diff,
            commands::task_review,
            commands::see_file,
            commands::add_comment,
            commands::rewrite_comment,
            commands::forget_comments,
            commands::list_files,
            commands::read_file,
            commands::open_editor,
            commands::open_project,
            commands::open_project_folder,
            commands::open_link,
            commands::save_settings,
            commands::revoke_command,
            commands::check_update,
            commands::download_update,
            commands::dismiss_news,
            commands::notify,
            commands::update_tray,
            commands::tray_words,
            commands::fit_tray_menu,
            commands::close_tray_menu,
            commands::press_tray,
            commands::stay_open,
            commands::quit,
            commands::install_update
        ])
        .run(tauri::generate_context!())
        .expect("Lacrax could not open");
}
