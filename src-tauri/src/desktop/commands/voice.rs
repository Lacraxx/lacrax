//! What the person says to a box instead of writing it.

use crate::{
    common::{Reason, Res},
    voice::{Voice, VoiceInfo},
};
use std::sync::Arc;
use tauri::{
    AppHandle, State,
    async_runtime::spawn_blocking,
    ipc::{InvokeBody, Request},
};
use tauri_plugin_opener::OpenerExt;

type Ear<'a> = State<'a, Arc<Voice>>;

#[tauri::command(async)]
pub(crate) fn voice_info(voice: Ear) -> VoiceInfo {
    voice.info()
}

/// It could not come, and the person tries again.
#[tauri::command(async)]
pub(crate) fn bring_voice(voice: Ear) {
    voice.get_ready();
}

#[tauri::command(async)]
pub(crate) fn prepare_voice(voice: Ear) -> Res<()> {
    voice.prepare()
}

#[tauri::command(async)]
pub(crate) fn listen(voice: Ear, language: String, names: Vec<String>) -> Res<()> {
    voice.listen(&language, &names)
}

/// The window waits for each one before the next: they arrive in order.
#[tauri::command(async)]
pub(crate) fn hear(voice: Ear, request: Request<'_>) {
    if let InvokeBody::Raw(samples) = request.body() {
        voice.hear(samples);
    }
}

/// It waits for the last words. On a thread of its own, since the window goes on asking.
#[tauri::command]
pub(crate) async fn stop_listening(voice: Ear<'_>) -> Res<String> {
    let voice = voice.inner().clone();
    spawn_blocking(move || voice.stop()).await.map_err(|e| Reason::Unexpected.with(e))?
}

#[tauri::command(async)]
pub(crate) fn forget_listening(voice: Ear) {
    voice.forget();
}

/// Where Windows says who can use the microphone.
#[tauri::command(async)]
pub(crate) fn open_microphone_settings(app: AppHandle) -> Res<()> {
    let page = "ms-settings:privacy-microphone";
    app.opener().open_url(page, None::<&str>).map_err(|e| Reason::LinkFailed.with(e))
}
