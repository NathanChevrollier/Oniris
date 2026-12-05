mod commands;
#[cfg(test)]
mod test_support;
mod events;
mod fullscreen;
mod hotkey;
mod job;
mod launch;
mod logging;
pub mod mcp_relay;
mod modules;
mod oauth_loopback;
#[cfg(any(debug_assertions, feature = "perf"))]
mod perf;
mod scheduler;
mod secrets_win;
mod state;
mod tray;
mod windows;

use tauri::Manager;

/// Côté app du serveur MCP, pour les tests d'intégration du relais.
#[doc(hidden)]
pub use modules::iris_mcp;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            // Second lancement pendant le démarrage : état pas encore géré, rien à ouvrir.
            if app.try_state::<state::AppState>().is_none() {
                return;
            }
            if let Err(e) = windows::open_panel(app) {
                tracing::error!("instance unique : {e}");
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::panel_open,
            commands::panel_close,
            commands::panel_toggle,
            commands::panel_pin,
            commands::panel_quick_done,
            commands::pill_resize,
            commands::settings_get,
            commands::settings_save,
            commands::tool_resolve,
            commands::tool_undo,
            commands::journal_list,
            modules::agenda::agenda_between,
            modules::agenda::agenda_month_days,
            modules::agenda::agenda_create,
            modules::agenda::agenda_delete,
            modules::agenda::agenda_calendars,
            modules::agenda::agenda_calendar_set_visible,
            modules::agenda::agenda_calendar_delete,
            modules::agenda::agenda_import_ics,
            modules::agenda::agenda_subscribe,
            modules::agenda::agenda_refresh,
            modules::reminders::reminders_list,
            modules::reminders::reminders_create,
            modules::reminders::reminders_complete,
            modules::reminders::reminders_delete,
            modules::notes::notes_list,
            modules::notes::notes_create,
            modules::notes::notes_update,
            modules::notes::notes_pin,
            modules::notes::notes_delete,
            modules::notes::notes_to_reminder,
            modules::timers::timers_list,
            modules::timers::timers_start,
            modules::timers::focus_start,
            modules::timers::timers_cancel,
            modules::alarms::alarms_state,
            modules::alarms::alarms_set,
            modules::alarms::alarms_cancel,
            modules::alarms::alarms_stop,
            modules::alarms::alarms_snooze,
            modules::clipboard::clipboard_list,
            modules::clipboard::clipboard_pin,
            modules::clipboard::clipboard_delete,
            modules::clipboard::clipboard_paste,
            modules::clipboard::clipboard_stats,
            modules::clipboard::clipboard_clear,
            modules::favorites::favorites_list,
            modules::favorites::favorites_reorder,
            modules::favorites::favorites_rename,
            modules::favorites::favorites_add,
            modules::favorites::favorites_delete,
            modules::favorites::favorites_open,
            modules::favorites::favorites_import_browsers,
            modules::favorites::favorites_import_file,
            modules::projects::projects_list,
            modules::projects::projects_pin,
            modules::projects::projects_hide,
            modules::projects::projects_set_roots,
            modules::projects::projects_resume,
            modules::weather::weather_get,
            modules::sites::sites_list,
            modules::sites::sites_set,
            modules::zenytt::vps_status,
            modules::zenytt::sites_import_from_zenytt,
            modules::accounts::accounts_list,
            modules::accounts::accounts_set_google_app,
            modules::accounts::accounts_set_spotify_app,
            modules::accounts::accounts_connect,
            modules::accounts::accounts_cancel,
            modules::accounts::accounts_remove,
            modules::accounts::accounts_set_color,
            modules::accounts::accounts_intro_take,
            modules::accounts::accounts_open_guide,
            modules::mail::mail_list,
            modules::mail::mail_read,
            modules::mail::mail_set_read,
            modules::mail::mail_archive,
            modules::mail::mail_delete,
            modules::mail::mail_send,
            modules::iris_briefing::iris_briefing,
            modules::iris_briefing::iris_briefing_act,
            modules::iris::iris_status,
            modules::iris::iris_draft_reply,
            modules::iris::iris_draft_reply_local,
            modules::iris::iris_pull_model,
            modules::iris::iris_install_ollama,
            modules::iris::iris_history,
            modules::iris::iris_journal,
            modules::iris::iris_history_clear,
            modules::iris::iris_memories,
            modules::iris::iris_memory_delete,
            modules::iris::iris_conversation_new,
            modules::iris::iris_ask,
            modules::iris::iris_cancel,
            modules::voice::install::voice_status,
            modules::voice::install::voice_install,
            modules::voice::capture::voice_devices,
            modules::voice::pipeline::voice_wake_state,
            modules::voice::pipeline::voice_expect_wake,
            modules::voice::pipeline::voice_false_wake,
            modules::voice::pipeline::voice_tap,
            modules::voice::pipeline::voice_set_paused,
            modules::voice::pipeline::voice_is_paused,
            modules::voice::azure::voice_azure_key_set,
            modules::voice::azure::voice_azure_key_status,
            modules::voice::azure::voice_azure_key_clear,
            modules::voice::azure::voice_azure_test,
            modules::voice::pipeline::voice_learn_count,
            modules::voice::pipeline::voice_learn_clear,
            modules::onboarding::onboarding_get,
            modules::onboarding::onboarding_set,
            modules::pc::pc_state,
            modules::pc::pc_set_volume,
            modules::pc::pc_set_mute,
            modules::pc::pc_sound,
            modules::pc::pc_apps,
            modules::pc::pc_batteries,
            modules::pc::pc_set_app,
            modules::pc::pc_outputs,
            modules::pc::pc_set_output,
            modules::pc::pc_set_bluetooth,
            modules::pc::pc_set_wifi,
            modules::pc::pc_set_default_output,
            modules::pc::pc_open_setting,
            modules::pc::pc_task_manager,
            modules::pc::pc_windows_settings,
            modules::pc::pc_power,
            modules::mail::mail_open_web,
            modules::mail::mail_open_link,
            modules::mail::mail_status,
            modules::palette::palette_rates,
            modules::palette::palette_web_search,
            modules::icons::search_icon,
            modules::smtc::music_now,
            modules::smtc::music_toggle,
            modules::smtc::music_next,
            modules::smtc::music_previous,
            modules::smtc::music_seek,
            modules::music::music_playlists,
            modules::music::music_set_favorites,
            modules::music::music_devices,
            modules::music::music_play_playlist,
            modules::music::music_play_search,
            modules::music::music_volume,
            modules::music::music_queue,
            modules::music::music_transfer,
            modules::indexer::index_status,
            modules::search::search_query,
            modules::search::search_open,
            modules::preview::search_preview,
            modules::palette::palette_move_app,
            modules::routines::routines_list,
            modules::routines::routines_save,
            modules::routines::routines_run,
            modules::taskbar::taskbar_list,
            modules::taskbar::taskbar_icon,
            modules::taskbar::taskbar_focus,
            modules::taskbar::taskbar_close,
            modules::taskbar::workspaces_list,
            modules::taskbar::workspaces_save,
            modules::taskbar::workspaces_rename,
            modules::taskbar::workspaces_delete,
            modules::taskbar::workspaces_restore,
            modules::screen::screen_vision_status,
            modules::screen::screen_vision_pull,
            modules::updater::update_status,
            modules::updater::update_check_now,
            modules::updater::update_restart,
            modules::updater::update_whats_new,
            #[cfg(any(debug_assertions, feature = "perf"))]
            perf::perf_frame,
            #[cfg(any(debug_assertions, feature = "perf"))]
            perf::perf_open_cycles
        ])
        .on_window_event(|window, event| {
            if window.label() == "panel" && matches!(event, tauri::WindowEvent::Focused(false)) {
                windows::close_on_blur(window.app_handle().clone());
            }
        })
        .setup(|app| {
            let guard = logging::init(&logging::log_dir());
            let mut st = match state::AppState::open(app.handle()) {
                Ok(st) => st,
                Err(e) => {
                    // Catégorie seulement : le texte brut peut contenir le chemin de la base (nom d'utilisateur).
                    let kind = startup_error_kind(e.as_ref());
                    tracing::error!("démarrage impossible : {kind}");
                    show_startup_error(&format!(
                        "Oniris n'a pas pu démarrer : {kind}. Le journal est dans {}.",
                        logging::log_dir().display()
                    ));
                    drop(guard); // vide le journal : `exit` ne lance pas les destructeurs
                    std::process::exit(1);
                }
            };
            st._log_guard = guard;
            let hotkey_cfg = st.hotkey.clone();
            let autostart = st.settings.read().autostart;
            app.manage(st);
            let _ = app.state::<state::AppState>().scheduler.set(scheduler::Scheduler::start(app.handle().clone()));
            // La pilule d'abord : rattrapages et purge partent sur d'autres fils.
            // Pas encore d'écran (session qui s'ouvre) : on continue sans pilule plutôt que d'échouer.
            if let Err(e) = windows::show_pill(app.handle()) {
                tracing::error!("pilule : affichage au démarrage impossible : {e}");
            }
            modules::reminders::start(app.handle());
            modules::timers::start(app.handle());
            modules::alarms::start(app.handle());
            modules::clipboard::start(app.handle());
            modules::weather::load(app.handle());
            tauri::async_runtime::spawn(modules::iris::ensure_ollama()); // tri des mails et briefing en ont besoin
            modules::iris_briefing::load(app.handle());
            modules::mail::start(app.handle());
            // Titre en cours dans la pilule : écoute SMTC (locale, par événements) même panneau fermé.
            if app.state::<state::AppState>().settings.read().pill_extras {
                modules::smtc::set_listening(app.handle(), true);
            }
            modules::sites::start(app.handle());
            modules::favicons::spawn(app.handle());
            modules::apps::start(app.handle());
            modules::pc::start(app.handle());
            modules::projects::refresh(app.handle());
            let h = app.handle().clone();
            tauri::async_runtime::spawn_blocking(move || modules::indexer::start(&h));
            tray::build(app.handle())?;
            tray::sync_autostart(app.handle(), autostart);
            modules::voice::pipeline::start(app.handle());
            modules::voice::wake::WakeListener::start(app.handle());
            hotkey::start_hook(app.handle().clone(), hotkey_cfg);
            fullscreen::start_watcher(app.handle().clone());
            modules::updater::start(app.handle());
            // Accueil non terminé : le panneau s'ouvre dessus, une fois par lancement (le temps que la page charge).
            if !modules::onboarding::load(&app.state::<state::AppState>().db.lock()).done {
                let h = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    if let Err(e) = windows::open_panel(&h) {
                        tracing::error!("accueil : ouverture du panneau : {e}");
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("erreur au lancement d'Oniris")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(st) = app.try_state::<state::AppState>() {
                    // Au plus 2 s pour le verrou puis 2 s pour le checkpoint.
                    if let Some(conn) = st.db.try_lock_for(std::time::Duration::from_secs(2)) {
                        if let Err(e) = oniris_core::checkpoint(&conn) {
                            tracing::warn!("checkpoint du WAL impossible : {e}");
                        }
                    }
                }
                modules::zenytt::shutdown(); // Zenytt ne survit pas à Oniris
                modules::updater::install_on_exit(app);
            }
        });
}

/// Boîte native synchrone : sûre sur le fil principal avant la boucle d'événements (le plugin dialog y bloquerait).
fn show_startup_error(text: &str) {
    use ::windows::core::{w, PCWSTR};
    use ::windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST};
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe { MessageBoxW(None, PCWSTR(wide.as_ptr()), w!("Oniris"), MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST) };
}

/// Catégorie fixe affichée à l'utilisateur ; jamais le texte brut de l'erreur (chemins, SQL).
pub fn startup_error_kind(e: &(dyn std::error::Error + 'static)) -> &'static str {
    use rusqlite::ErrorCode::*;
    let mut cur = Some(e);
    while let Some(err) = cur {
        if let Some(rusqlite::Error::SqliteFailure(f, _)) = err.downcast_ref::<rusqlite::Error>() {
            match f.code {
                DatabaseBusy | DatabaseLocked => return "base de données verrouillée",
                DatabaseCorrupt | NotADatabase => return "base de données endommagée",
                CannotOpen | ReadOnly | PermissionDenied => return "dossier inaccessible",
                _ => {}
            }
        }
        if let Some(io) = err.downcast_ref::<std::io::Error>() {
            if matches!(io.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound) {
                return "dossier inaccessible";
            }
        }
        cur = err.source();
    }
    "erreur inattendue"
}

#[cfg(test)]
mod tests {
    use super::startup_error_kind;
    use rusqlite::ffi;

    fn sqlite(code: i32) -> rusqlite::Error {
        rusqlite::Error::SqliteFailure(ffi::Error::new(code), None)
    }
    #[test]
    fn categories_d_erreur_de_demarrage() {
        assert_eq!(startup_error_kind(&sqlite(ffi::SQLITE_BUSY)), "base de données verrouillée");
        assert_eq!(startup_error_kind(&sqlite(ffi::SQLITE_CORRUPT)), "base de données endommagée");
        assert_eq!(startup_error_kind(&sqlite(ffi::SQLITE_NOTADB)), "base de données endommagée");
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(startup_error_kind(&denied), "dossier inaccessible");
        let wrapped = oniris_core::CoreError::Io(denied);
        assert_eq!(startup_error_kind(&wrapped), "dossier inaccessible");
        assert_eq!(startup_error_kind(&oniris_core::CoreError::Invalid("x".into())), "erreur inattendue");
    }

    /// Une commande synchrone tourne sur le fil principal (celui des fenêtres) : toute commande qui verrouille
    /// la base doit être `#[tauri::command(async)]` ou `async fn`. Même règle pour l'ouverture du panneau.
    #[test]
    fn la_base_n_est_jamais_verrouillee_sur_le_fil_principal() {
        let sources = [
            ("commands.rs", include_str!("commands.rs")),
            ("accounts.rs", include_str!("modules/accounts.rs")),
            ("agenda.rs", include_str!("modules/agenda.rs")),
            ("clipboard.rs", include_str!("modules/clipboard.rs")),
            ("favorites.rs", include_str!("modules/favorites.rs")),
            ("iris.rs", include_str!("modules/iris.rs")),
            ("iris_briefing.rs", include_str!("modules/iris_briefing.rs")),
            ("mail.rs", include_str!("modules/mail.rs")),
            ("music.rs", include_str!("modules/music.rs")),
            ("notes.rs", include_str!("modules/notes.rs")),
            ("onboarding.rs", include_str!("modules/onboarding.rs")),
            ("projects.rs", include_str!("modules/projects.rs")),
            ("reminders.rs", include_str!("modules/reminders.rs")),
            ("search.rs", include_str!("modules/search.rs")),
            ("sites.rs", include_str!("modules/sites.rs")),
            ("smtc.rs", include_str!("modules/smtc.rs")),
            ("system.rs", include_str!("modules/system.rs")),
            ("timers.rs", include_str!("modules/timers.rs")),
            ("voice/capture.rs", include_str!("modules/voice/capture.rs")),
            ("voice/install.rs", include_str!("modules/voice/install.rs")),
            ("weather.rs", include_str!("modules/weather.rs")),
            ("zenytt.rs", include_str!("modules/zenytt.rs")),
        ];
        let touches_db = |body: &str| body.contains("db.lock") || body.contains(".journal(");
        for (file, src) in sources {
            for cmd in src.split("#[tauri::command]").skip(1) {
                let body = &cmd[..cmd.find("\n}").unwrap_or(cmd.len())];
                let head = body.trim_start().lines().next().unwrap_or("");
                assert!(!(head.starts_with("pub fn") && touches_db(body)), "{file} : commande synchrone qui touche la base : {head}");
            }
        }
        let search = include_str!("modules/search.rs");
        let query = &search[search.find("pub async fn search_query").unwrap()..];
        let query = &query[..query.find("
}").unwrap()];
        assert!(!query.contains("db.lock") && !query.contains("st.db"), "search_query lit les caches, jamais la base");
        for module in [include_str!("modules/weather.rs"), include_str!("modules/mail.rs"), include_str!("modules/music.rs"), include_str!("modules/iris_briefing.rs")] {
            let open = module.split("pub fn on_panel_open").nth(1).expect("on_panel_open");
            assert!(!touches_db(&open[..open.find("\n}").unwrap()]), "on_panel_open ne doit pas verrouiller la base");
        }
    }
}

#[cfg(test)]
mod acl_tests {
    /// Avec un manifeste ACL, Tauri refuse en silence toute commande qui n'y est pas déclarée et autorisée.
    #[test]
    fn chaque_commande_enregistree_est_declaree_et_autorisee() {
        let lib = include_str!("lib.rs");
        let handler = &lib[lib.find("generate_handler![").unwrap()..];
        let handler = &handler[..handler.find(']').unwrap()];
        let build = include_str!("../build.rs");
        let caps = [include_str!("../capabilities/panel.json"), include_str!("../capabilities/pill.json")].concat();
        let names = handler.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.trim_end_matches(',').rsplit("::").next().unwrap());
        let mut missing = Vec::new();
        for n in names {
            let allow = format!("\"allow-{}\"", n.replace('_', "-"));
            if !build.contains(&format!("\"{n}\",")) || !caps.contains(&allow) {
                missing.push(n);
            }
        }
        assert!(missing.is_empty(), "commandes refusées par l'ACL : {missing:?}");
    }
}
