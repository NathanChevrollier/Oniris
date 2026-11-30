//! Inventaire des applications du menu Démarrer : balayage en tâche de fond, jamais sur le chemin d'ouverture.
use crate::state::AppState;
use oniris_core::apps;
use oniris_core::time_util::now_ms;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

static SCANNING: AtomicBool = AtomicBool::new(false);

/// Libère `SCANNING` même si le balayage panique.
struct ScanGuard;
impl Drop for ScanGuard {
    fn drop(&mut self) {
        SCANNING.store(false, Ordering::SeqCst);
    }
}

/// Menus Démarrer (récursifs, utilisateur d'abord : il gagne les doublons) puis Bureaux (à plat, comme la
/// recherche de Windows : beaucoup de jeux n'y ont que leur raccourci), via les dossiers connus.
pub(crate) fn shortcut_dirs() -> Vec<(PathBuf, bool)> {
    [(&FOLDERID_Programs, true), (&FOLDERID_CommonPrograms, true), (&FOLDERID_Desktop, false), (&FOLDERID_PublicDesktop, false)]
        .into_iter()
        .filter_map(|(id, recursive)| unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s.map(|s| (PathBuf::from(s), recursive))
        })
        .collect()
}

/// Applications du menu Démarrer vues par Windows (Store compris), en JSON ; vide si PowerShell échoue.
pub(crate) fn start_apps_json() -> String {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-StartApps | Select-Object Name,AppID | ConvertTo-Json -Compress"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            tracing::warn!("applications : Get-StartApps indisponible");
            String::new()
        }
    }
}

/// Lance un balayage sur un fil dédié ; ignoré si un autre est en cours.
pub fn refresh(app: &AppHandle) {
    if SCANNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new().name("oniris-apps".into()).spawn(move || {
        let _guard = ScanGuard;
        let items = apps::merge_start_apps(apps::scan(&shortcut_dirs()), &start_apps_json());
        tracing::info!("applications : {} entrées", items.len());
        app.state::<AppState>().apps.set(items, now_ms());
    });
    if let Err(e) = spawned {
        SCANNING.store(false, Ordering::SeqCst);
        tracing::error!("applications : fil impossible : {e}");
    }
}

/// Au démarrage. Les lancements d'`apps.launch` (IRIS, voix, barre) comptent dans les applis fréquentes.
pub fn start(app: &AppHandle) {
    let h = app.clone();
    let _ = app.state::<AppState>().apps.on_launch.set(Box::new(move |key| crate::modules::search::record_use(&h, oniris_core::search::ItemKind::App, key)));
    refresh(app);
}

/// Appelé par `windows::open_panel` : rebalaie si l'inventaire a plus de 6 h. Ne bloque pas.
pub fn on_panel_open(app: &AppHandle) {
    if app.state::<AppState>().apps.stale(now_ms()) {
        refresh(app);
    }
}

#[cfg(test)]
mod zz_probe {
    #[test]
    #[ignore]
    fn zz_resolution_reelle() {
        let inv = oniris_core::apps::Inventory::default();
        inv.set(oniris_core::apps::merge_start_apps(oniris_core::apps::scan(&super::shortcut_dirs()), &super::start_apps_json()), 0);
        for q in ["VS Code", "vscode", "ONIX", "discorde", "Visual Studio Code", "Microsoft Edge", "Edge", "Discord", "Spotify", "Steam", "Chrome", "Rocket League", "Obsidian", "Oniris", "Onyx", "explorateur", "Paramètres", "Calculatrice", "Bloc-notes", "Word", "Epic Games"] {
            println!("PROBE {q:>20} -> {:?}", inv.resolve(q).map(|(k, t)| (t, k)));
        }
        println!("PROBE {:>20} -> {}", "(introuvable)", inv.not_found("Spotifaille Studio"));
    }
}
