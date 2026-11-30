use crate::hotkey::HotkeyConfig;
use crate::scheduler::Scheduler;
use oniris_core::accounts::TokenCache;
use oniris_core::events::Events;
use oniris_core::oauth::{providers, Provider, ProviderConfig};
use oniris_core::secrets::{SecretStore, GOOGLE_CLIENT_SECRET};
use oniris_core::tools::{Tool, ToolBroker};
use oniris_core::{migrate, open_db, load_settings, Db, Settings, CORE_MIGRATIONS};
use parking_lot::{Mutex, RwLock};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Manager};

pub struct AppState {
    pub panel_open: AtomicBool,
    /// Fenêtre au premier plan avant l'ouverture du panneau (HWND en entier, 0 si inconnue ou à nous) :
    /// cible du collage depuis l'historique du presse-papiers.
    pub prev_foreground: AtomicIsize,
    pub hide_pill_in_fullscreen: AtomicBool,
    /// État de « Mettre la voix en pause » : le push-to-talk n'ouvre plus le micro.
    pub voice_paused: AtomicBool,
    /// Seule voix d'IRIS (une à la fois) : le pipeline vocal la coupe sur un nouvel appui ou Échap.
    pub speaker: Arc<crate::modules::voice::piper::PiperSpeaker>,
    /// Seule connexion du processus.
    pub db: Db,
    /// Client HTTP partagé (météo) : délai 8 s, agent générique. `None` s'il n'a pas pu être construit :
    /// la météo est alors indisponible, mais l'app démarre.
    pub http: Option<reqwest::Client>,
    /// Client des API de comptes en ligne : délai 15 s.
    pub account_http: reqwest::Client,
    /// Coffre Windows : secret client Google et jetons d'actualisation.
    pub secrets: Arc<dyn SecretStore>,
    /// Jetons d'accès en mémoire, actualisés à la demande.
    pub accounts: Arc<TokenCache>,
    /// Connexion OAuth en cours (une seule, annulable).
    pub flight: crate::modules::accounts::Flight,
    /// Outils et playlists Spotify (Web API).
    pub spotify: Arc<oniris_core::music::tools::Web>,
    pub settings: RwLock<Settings>,
    /// Seul point de passage des actions d'IRIS ; ses outils sont fixés dans `AppState::open`.
    pub broker: Arc<ToolBroker>,
    /// Relu par le crochet clavier à chaque touche : n'écrire que brièvement, sans E/S.
    pub hotkey: Arc<RwLock<HotkeyConfig>>,
    /// Notifie panneau et pilule qu'un sujet de données a changé.
    pub events: Arc<dyn Events>,
    /// Rempli dans `setup` après `manage` (il a besoin de l'`AppHandle`).
    pub scheduler: OnceLock<Arc<Scheduler>>,
    /// Rempli au démarrage par `modules::indexer::start` (sur un autre fil) ; `None` avant.
    pub indexer: OnceLock<crate::modules::indexer::Indexer>,
    /// Applications du menu Démarrer (rempli par `modules::apps`).
    pub apps: Arc<oniris_core::apps::Inventory>,
    /// Copie mémoire de la table `usage`, chargée à l'ouverture : la frappe ne lit jamais la base.
    pub usage: RwLock<oniris_core::search::UsageMap>,
    /// Entrées de recherche des favoris, reconstruites sur `Topic::Favorites` (la frappe ne lit jamais la base).
    pub favorites: RwLock<Arc<Vec<oniris_core::search::Item>>>,
    /// Entrées de recherche des notes, reconstruites sur `Topic::Notes` (la frappe ne lit jamais la base).
    pub notes: RwLock<Arc<Vec<oniris_core::search::Item>>>,
    /// Inventaire des projets, recalculé en tâche de fond (`modules::projects`).
    pub projects: RwLock<oniris_core::projects::ProjectsCache>,
    /// Plus récent numéro de requête reçu par `search_query` (les plus anciennes abandonnent).
    pub search_req: AtomicU32,
    /// Garde le journal fichier vivant (vidage à la fermeture).
    pub _log_guard: Option<tracing_appender::non_blocking::WorkerGuard>,
}

impl AppState {
    /// Ouvre `%APPDATA%\Oniris\oniris.db`, migre, charge les réglages et construit le courtier.
    /// `app` : pour les événements et les outils qui en auront besoin.
    pub fn open(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let appdata = std::env::var_os("APPDATA").ok_or("variable APPDATA absente")?;
        let dir = std::path::Path::new(&appdata).join("Oniris");
        std::fs::create_dir_all(&dir)?;
        let mut conn = open_db(&dir.join("oniris.db"))?;
        migrate(&mut conn, CORE_MIGRATIONS)?;
        let s = load_settings(&conn)?;
        if let Err(e) = oniris_core::search::prune_stale(&conn, oniris_core::time_util::now_ms()) {
            tracing::warn!("recherche : élagage de l'usage impossible : {e}");
        }
        let usage = oniris_core::search::load(&conn)?;
        let favorites = oniris_core::favorites::items(&conn);
        let db = Arc::new(Mutex::new(conn));
        let clock = Arc::new(|| oniris_core::time_util::now_ms() as u64);
        let events: Arc<dyn Events> = Arc::new(crate::events::TauriEvents(app.clone()));
        let apps = Arc::new(oniris_core::apps::Inventory::default());
        let opener: Arc<dyn oniris_core::launch::Opener> = Arc::new(crate::launch::RealOpener);
        let secrets: Arc<dyn SecretStore> = Arc::new(crate::secrets_win::WinCredentials);
        let account_http = oniris_core::accounts::client()?;
        let handle = app.clone();
        let accounts = Arc::new(TokenCache::new(db.clone(), secrets.clone(), events.clone(), account_http.clone(), Arc::new(move |p| provider_config(&handle, p))));
        let spotify = oniris_core::music::tools::Web::new(db.clone(), events.clone(), accounts.clone(), oniris_core::music::spotify::Client::new(account_http.clone()).with_launcher(crate::modules::music::spotify_launcher()));
        let handle = app.clone();
        let roots: oniris_core::apps::tools::Roots = Arc::new(move || {
            let st = handle.state::<AppState>();
            let s = st.settings.read();
            crate::modules::indexer::effective_roots(&s.search_roots, &s.projects_roots, dirs::home_dir())
        });
        let handle = app.clone();
        let projects: oniris_core::projects::tools::Source = Arc::new(move || handle.state::<AppState>().projects.read().list.clone());
        let handle = app.clone();
        let resume_env: oniris_core::projects::tools::ResumeEnv = Arc::new(move || crate::modules::projects::resume_env(&handle));
        let handle = app.clone();
        let sites: oniris_core::sites::tools::Source = Arc::new(move || crate::modules::sites::list(&handle.state::<AppState>()));
        let handle = app.clone();
        let vps: oniris_core::sites::tools::VpsSource = Arc::new(move || crate::modules::zenytt::status(&handle));
        let handle = app.clone();
        let allowlist: oniris_core::general::shell::Allowlist = Arc::new(move || handle.state::<AppState>().settings.read().iris_shell_allowlist.clone());
        let handle = app.clone();
        let work_dirs: oniris_core::general::files::WorkDirs = Arc::new(move || handle.state::<AppState>().settings.read().iris_work_dirs.clone());
        let home = dirs::home_dir().ok_or("dossier utilisateur introuvable")?;
        let tools = tools(ToolDeps {
            db: db.clone(), events: events.clone(), opener, apps: apps.clone(), accounts: accounts.clone(), spotify: spotify.clone(),
            account_http: account_http.clone(), roots, projects, resume_env, sites, vps, allowlist, work_dirs, home,
        });
        let broker = Arc::new(ToolBroker::new(db.clone(), clock, tools)?);
        crate::modules::routines::bind(app, &broker, &db);
        crate::modules::screen::bind(app);
        let notes = crate::modules::search::note_items(&db);
        broker.mark_interrupted();
        broker.expire_stale();
        Ok(Self {
            panel_open: AtomicBool::new(false),
            prev_foreground: AtomicIsize::new(0),
            voice_paused: AtomicBool::new(false),
            speaker: Arc::new(crate::modules::voice::piper::PiperSpeaker::new(crate::modules::voice::install::voice_dir(), Arc::new(crate::modules::voice::playback::CpalOut))),
            hide_pill_in_fullscreen: AtomicBool::new(s.hide_pill_in_fullscreen),
            hotkey: Arc::new(RwLock::new(HotkeyConfig::of(&s))),
            events,
            scheduler: OnceLock::new(),
            indexer: OnceLock::new(),
            apps,
            usage: RwLock::new(usage),
            favorites: RwLock::new(Arc::new(favorites)),
            notes: RwLock::new(Arc::new(notes)),
            projects: RwLock::default(),
            search_req: AtomicU32::new(0),
            http: oniris_core::weather::client()
                .inspect_err(|e| tracing::error!("météo : client HTTP impossible, météo indisponible : {e}"))
                .ok(),
            account_http,
            secrets,
            accounts,
            flight: Default::default(),
            spotify,
            _log_guard: None,
            db,
            broker,
            settings: RwLock::new(s),
        })
    }
}

/// Ce dont les outils ont besoin au-delà de la base : sources lues dans l'application, injectées pour que les tests
/// construisent exactement la même liste (`tools`).
pub struct ToolDeps {
    pub db: Db,
    pub events: Arc<dyn Events>,
    pub opener: Arc<dyn oniris_core::launch::Opener>,
    pub apps: Arc<oniris_core::apps::Inventory>,
    pub accounts: Arc<TokenCache>,
    pub spotify: Arc<oniris_core::music::tools::Web>,
    pub account_http: reqwest::Client,
    pub roots: oniris_core::apps::tools::Roots,
    pub projects: oniris_core::projects::tools::Source,
    pub resume_env: oniris_core::projects::tools::ResumeEnv,
    pub sites: oniris_core::sites::tools::Source,
    pub vps: oniris_core::sites::tools::VpsSource,
    pub allowlist: oniris_core::general::shell::Allowlist,
    pub work_dirs: oniris_core::general::files::WorkDirs,
    pub home: std::path::PathBuf,
}

/// Tous les outils du courtier (les plans 2 à 5 ajoutent les leurs ici).
pub fn tools(d: ToolDeps) -> Vec<Arc<dyn Tool>> {
    let ToolDeps { db, events, opener, apps, accounts, spotify, account_http, roots, projects, resume_env, sites, vps, allowlist, work_dirs, home } = d;
    let mut tools: Vec<Arc<dyn Tool>> = vec![];
    tools.extend(oniris_core::agenda::tools::all(&db, &events));
    tools.extend(oniris_core::reminders::tools::all(&db, &events));
    tools.extend(oniris_core::notes::tools::all(&db, &events));
    tools.extend(oniris_core::timers::tools::all(&db, &events));
    tools.extend(oniris_core::alarms::tools::all(&db, &events));
    tools.extend(oniris_core::clipboard::tools::all(&db));
    let snapshot: oniris_core::system::tools::Snapshot = Arc::new(crate::modules::system::snapshot);
    tools.extend(oniris_core::system::tools::all(&snapshot));
    tools.extend(oniris_core::weather::tools::all(&db));
    let win: Arc<dyn oniris_core::general::windows::WindowControl> = Arc::new(crate::modules::general::Win32Windows);
    tools.extend(oniris_core::apps::tools::all(&opener, roots, &apps, &win));
    tools.extend(oniris_core::favorites::tools::all(&db, &events, &opener));
    tools.extend(oniris_core::iris::memory::all(&db, &events));
    tools.extend(oniris_core::projects::tools::all(&projects));
    tools.push(Arc::new(oniris_core::projects::tools::Resume { source: projects, env: resume_env, opener: opener.clone() }));
    tools.extend(oniris_core::accounts::tools::all(&db));
    let gmail = oniris_core::mail::gmail::Client::new(account_http);
    tools.extend(oniris_core::mail::tools::all(&db, &events, &accounts, gmail, &opener));
    tools.extend(oniris_core::calendar::all(&db));
    let media: Arc<dyn oniris_core::music::MediaControl> = Arc::new(crate::modules::smtc::Smtc);
    tools.extend(oniris_core::music::tools::all(&media, &spotify));
    tools.push(Arc::new(oniris_core::sites::tools::Status { source: sites }));
    tools.push(Arc::new(oniris_core::sites::tools::Vps { source: vps }));
    let shell: Arc<dyn oniris_core::general::shell::ShellExec> = Arc::new(crate::modules::general::RealShell);
    let elevated = crate::modules::general::is_elevated();
    tools.extend(oniris_core::general::shell::all(&shell, allowlist, home, Arc::new(move || elevated)));
    let recycler: Arc<dyn oniris_core::general::recycle::Recycler> = Arc::new(crate::modules::general::ShellRecycler);
    tools.extend(oniris_core::general::files::all(&recycler, work_dirs, oniris_core::general::files::protected_dirs()));
    tools.extend(oniris_core::general::windows::all(&win, &apps));
    tools.extend(oniris_core::workspaces::tools::all(&db, &win, &apps, &opener));
    let pc: Arc<dyn oniris_core::general::pc::PcControl> = Arc::new(crate::modules::pc::Win32Pc);
    tools.extend(oniris_core::general::pc::all(&pc));
    tools.extend(crate::modules::routines::tools(&db));
    tools.push(crate::modules::screen::tool());
    tools
}

/// Configuration OAuth courante : identifiant client des réglages, secret Google du coffre ; `None` si non configuré.
pub fn provider_config(app: &AppHandle, p: Provider) -> Option<ProviderConfig> {
    let st = app.state::<AppState>();
    let (google, spotify) = {
        let s = st.settings.read();
        (s.google_client_id.clone(), s.spotify_client_id.clone())
    };
    match p {
        Provider::Google if !google.is_empty() => st.secrets.get(GOOGLE_CLIENT_SECRET).map(|sec| providers::google(&google, Some(sec))),
        Provider::Spotify if !spotify.is_empty() => Some(providers::spotify(&spotify)),
        _ => None,
    }
}
