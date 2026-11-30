//! Liste des fenêtres ouvertes du panneau (comme la barre des tâches) et espaces de travail. Le choix des
//! fenêtres et le stockage sont dans `oniris_core::workspaces` ; les fenêtres sont celles de `Win32Windows`.
use crate::commands::dispatch_as_user;
use crate::modules::general::Win32Windows;
use crate::state::AppState;
use oniris_core::general::windows::WindowControl;
use oniris_core::tools::ToolOutcome;
use oniris_core::workspaces::{self, AppGroup};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;
use tauri::{AppHandle, State};

/// Sources d'icône de la dernière liste : l'interface ne peut en demander aucune autre.
static LISTED: Mutex<Option<HashSet<String>>> = parking_lot::const_mutex(None);

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn taskbar_list() -> Result<Vec<AppGroup>, String> {
    let groups = blocking(|| workspaces::group_windows(&Win32Windows.list())).await?;
    *LISTED.lock() = Some(groups.iter().map(|g| g.key.clone()).collect());
    Ok(groups)
}

/// Icône (data URI PNG) de l'application d'un groupe de la dernière liste.
#[tauri::command]
pub async fn taskbar_icon(key: String) -> Result<Option<String>, String> {
    if !LISTED.lock().as_ref().is_some_and(|l| l.contains(&key)) {
        return Err("application inconnue".into());
    }
    blocking(move || crate::modules::icons::exe_icon(&key)).await
}

#[tauri::command]
pub async fn taskbar_focus(id: isize) -> Result<(), String> {
    blocking(move || Win32Windows.activate(id)).await?
}

/// Demande de fermeture (`WM_CLOSE`) : l'application peut proposer d'enregistrer.
#[tauri::command]
pub async fn taskbar_close(id: isize) -> Result<(), String> {
    blocking(move || Win32Windows.close_window(id)).await?
}

#[derive(Serialize)]
pub struct WorkspaceView {
    id: i64,
    name: String,
    windows: usize,
    apps: Vec<String>,
}

#[tauri::command]
pub async fn workspaces_list(state: State<'_, AppState>) -> Result<Vec<WorkspaceView>, String> {
    let all = workspaces::list(&state.db.lock()).map_err(|e| e.to_string())?;
    Ok(all.into_iter().map(|w| WorkspaceView { id: w.id, name: w.name, windows: w.windows.len(), apps: workspaces::app_names(&w.windows) }).collect())
}

/// Enregistre la disposition actuelle sous `name` (remplace l'espace du même nom).
#[tauri::command]
pub async fn workspaces_save(state: State<'_, AppState>, name: String) -> Result<(), String> {
    let (db, inv) = (state.db.clone(), state.apps.clone());
    let win: Arc<dyn WindowControl> = Arc::new(Win32Windows);
    workspaces::tools::save_current(&db, &win, &inv, &name).await.map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn workspaces_rename(state: State<'_, AppState>, id: i64, name: String) -> Result<(), String> {
    workspaces::rename(&state.db.lock(), id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn workspaces_delete(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    workspaces::delete(&state.db.lock(), id).map(|_| ()).map_err(|e| e.to_string())
}

/// Même chemin qu'IRIS (journalisé comme une demande de l'utilisateur) ; rend le compte rendu.
#[tauri::command]
pub async fn workspaces_restore(app: AppHandle, name: String) -> Result<Value, String> {
    match dispatch_as_user(&app, "workspace.restore", json!({ "name": name })).await {
        ToolOutcome::Done { output, .. } => Ok(output),
        ToolOutcome::Failed { error, .. } => Err(error),
        _ => Err("action refusée".into()),
    }
}
