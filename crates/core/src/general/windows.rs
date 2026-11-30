//! Outils `apps.focus`, `apps.move` (libres) et `apps.close` (confirmation, `WM_CLOSE`) ; le vrai contrôle vit
//! dans src-tauri. Le choix de l'écran et le calcul du rectangle cible sont purs (ici, testés).
use crate::apps::Inventory;
use crate::tools::helpers::{bad, failed, low, parse, spec};
use crate::tools::{ConfirmationText, Permission, Risk, Tool, ToolError, ToolResult, ToolSpec};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// Attente maximale de la fenêtre d'une application qu'on vient de lancer, et pas du sondage.
pub const WAIT_MS: u64 = 15_000;
pub const POLL_MS: u64 = 150;
/// Appli déjà ouverte sans nouvelle fenêtre après ce délai : instance unique qui a réactivé la sienne.
pub const REUSE_AFTER_MS: u64 = 2_000;

/// Rectangle en pixels écran (bords droit et bas exclus).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Un écran : sa surface entière et sa zone de travail (hors barre des tâches).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub area: Rect,
    pub work: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Left,
    Right,
    Primary,
    Secondary,
    /// Rang 1..n de gauche à droite.
    Number(usize),
}

/// État d'une fenêtre : normale, maximisée ou réduite.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WinState {
    #[default]
    Normal,
    Max,
    Min,
}

/// Où poser une fenêtre : écran (rang 1..n de gauche à droite), position et taille en ‰ de la zone de travail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct Spot {
    pub screen: usize,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default)]
    pub state: WinState,
}

impl Spot {
    /// Rectangle en pixels dans la zone de travail `work` (taille d'au moins 1 px).
    pub fn rect(&self, work: Rect) -> Rect {
        let (ww, wh) = (i64::from(work.right - work.left), i64::from(work.bottom - work.top));
        let at = |o: i32, v: i32, len: i64| o + (i64::from(v) * len / 1000) as i32;
        let (left, top) = (at(work.left, self.x, ww), at(work.top, self.y, wh));
        Rect { left, top, right: left + (i64::from(self.w) * ww / 1000).max(1) as i32, bottom: top + (i64::from(self.h) * wh / 1000).max(1) as i32 }
    }
    /// Position relevée de `r` dans la zone de travail `work` (inverse de `rect`).
    pub fn of(screen: usize, r: Rect, work: Rect, state: WinState) -> Spot {
        let (ww, wh) = (i64::from((work.right - work.left).max(1)), i64::from((work.bottom - work.top).max(1)));
        let per = |v: i32, len: i64| (i64::from(v) * 1000 / len) as i32;
        Spot { screen, x: per(r.left - work.left, ww), y: per(r.top - work.top, wh), w: per(r.right - r.left, ww), h: per(r.bottom - r.top, wh), state }
    }
}

/// Rang (1..n, de gauche à droite) de l'écran qui contient le plus de `r` ; 1 si aucun ne le touche.
pub fn monitor_rank(monitors: &[Monitor], r: Rect) -> usize {
    let mut sorted = monitors.to_vec();
    sorted.sort_by_key(|m| (m.area.left, m.area.top));
    let overlap = |m: &Monitor| {
        let (w, h) = (r.right.min(m.area.right) - r.left.max(m.area.left), r.bottom.min(m.area.bottom) - r.top.max(m.area.top));
        i64::from(w.max(0)) * i64::from(h.max(0))
    };
    sorted.iter().enumerate().max_by_key(|(i, m)| (overlap(m), std::cmp::Reverse(*i))).map_or(1, |(i, _)| i + 1)
}

/// Écran de rang `rank`, ou le dernier s'il y en a moins (espace enregistré sur un poste à plus d'écrans).
pub fn monitor_or_last(monitors: &[Monitor], rank: usize) -> Result<Monitor, String> {
    pick_monitor(monitors, Screen::Number(rank.clamp(1, monitors.len().max(1))))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Full,
    LeftHalf,
    RightHalf,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub screen: Screen,
    pub layout: Layout,
}

/// Relevé pris avant un lancement : fenêtres déjà ouvertes de l'application et fenêtre au premier plan (si ce
/// n'est pas Oniris). Identifiants de fenêtre opaques.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Before {
    pub windows: Vec<isize>,
    pub foreground: Option<isize>,
}

/// `app_key` : clé de l'inventaire (raccourci `.lnk`/`.url` ou `shell:AppsFolder\…`) ; `title` : son nom, pour
/// retrouver les fenêtres quand le raccourci ne désigne pas d'exécutable.
pub trait WindowControl: Send + Sync {
    fn focus(&self, app_key: &str, title: &str) -> Result<(), String>;
    /// Demande polie (`WM_CLOSE`) : l'application peut proposer d'enregistrer. Jamais `TerminateProcess`.
    fn close(&self, app_key: &str, title: &str) -> Result<(), String>;
    fn before(&self, app_key: &str, title: &str) -> Before;
    /// Avec `before` (juste après un lancement) : attend la fenêtre (`choose_window`, `WAIT_MS` au plus) ; sinon
    /// prend la fenêtre ouverte. La place (si `placement`), puis rend le premier plan à la fenêtre qui l'avait si
    /// `keep_focus`. Bloquant. Rend `false` si Windows a refusé de rendre le premier plan.
    fn place(&self, app_key: &str, title: &str, placement: Option<Placement>, before: Option<&Before>, keep_focus: bool) -> Result<bool, String>;
    /// Fenêtres ouvertes (hors Oniris, fenêtres d'outil et barre des tâches), dans l'ordre de Z.
    fn list(&self) -> Vec<WinInfo> {
        vec![]
    }
    fn monitors(&self) -> Vec<Monitor> {
        vec![]
    }
    /// Indices de reconnaissance de l'application (raccourci lu), comme `focus` et `place`.
    fn hints(&self, app_key: &str, title: &str) -> AppHints {
        AppHints::from_key(app_key, title)
    }
    /// Premier plan à une fenêtre de `list` (restaurée si réduite).
    fn activate(&self, _id: isize) -> Result<(), String> {
        Err("non pris en charge".into())
    }
    /// `WM_CLOSE` sur une fenêtre de `list`, jamais `TerminateProcess`.
    fn close_window(&self, _id: isize) -> Result<(), String> {
        Err("non pris en charge".into())
    }
    /// Pose les fenêtres de l'application, dans l'ordre de `find_app_windows`, sans prendre le focus. `wait` : on
    /// vient de la lancer, on attend sa fenêtre. Rend le nombre de fenêtres posées.
    fn arrange(&self, _app_key: &str, _title: &str, _spots: &[Spot], _wait: bool) -> Result<usize, String> {
        Err("non pris en charge".into())
    }
}

/// Fenêtre à placer : une nouvelle, sinon (après `REUSE_AFTER_MS`) une déjà ouverte avant le lancement.
pub fn choose_window(before: &[isize], now: &[isize], waited_ms: u64) -> Option<isize> {
    let fresh = now.iter().find(|h| !before.contains(h));
    fresh.or_else(|| now.iter().find(|h| waited_ms >= REUSE_AFTER_MS && before.contains(h))).copied()
}

/// Fenêtre de premier niveau sans propriétaire, telle que relevée (ordre de Z conservé : la plus récente d'abord).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WinInfo {
    pub id: isize,
    pub pid: u32,
    /// Chemin complet de l'image du processus (vide si illisible).
    pub exe: String,
    /// Nom de produit (ou description) de l'exécutable.
    pub product: String,
    /// AppUserModelID de la fenêtre, sinon de son processus (applis empaquetées).
    pub aumid: String,
    pub title: String,
    pub visible: bool,
    /// Masquée par DWM (autre bureau virtuel, appli suspendue).
    pub cloaked: bool,
    pub area: i64,
    /// Rectangle à l'écran (réduite : sa position normale) et état.
    pub rect: Rect,
    pub state: WinState,
    pub foreground: bool,
}

/// Ce qu'on sait de l'application : son nom et, selon sa clé, son AppID, la cible et les arguments du raccourci.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppHints {
    pub title: String,
    pub aumid: String,
    pub target: String,
    pub args: String,
}

impl AppHints {
    /// Indices tirés de la seule clé (AppID d'une clé `shell:AppsFolder\…`) ; le raccourci est lu à part.
    pub fn from_key(app_key: &str, title: &str) -> Self {
        let aumid = app_key.strip_prefix(crate::apps::APPS_FOLDER).unwrap_or_default().to_string();
        AppHints { title: title.into(), aumid, ..Default::default() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// Fenêtres principales, la meilleure d'abord.
    Windows(Vec<isize>),
    /// Processus présent, mais aucune fenêtre affichée : réduite dans la zone de notification.
    InTray,
    Closed,
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn file_stem(path: &str) -> &str {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// Fenêtres de l'application, par indices de plus en plus faibles : AppUserModelID, exécutable cible du raccourci,
/// nom d'exécutable ou de produit (arguments du lanceur, dossier d'installation, nom de l'appli), puis titre. Une
/// méthode sans fenêtre affichée passe la main à la suivante.
pub fn find_app_windows(wins: &[WinInfo], app: &AppHints) -> Found {
    let target = app.target.to_lowercase();
    // `Update.exe --processStart Discord.exe` : l'exécutable lancé, puis le dossier du lanceur (…\Discord\Update.exe).
    let mut names: Vec<String> = app.args.split_whitespace().map(|a| a.trim_matches('"')).filter(|a| a.to_lowercase().ends_with(".exe")).map(|a| norm(file_stem(a))).collect();
    if let Some(dir) = app.target.rsplit(['\\', '/']).nth(1) {
        names.push(norm(dir));
    }
    names.push(norm(&app.title));
    names.retain(|n| !n.is_empty());
    let by_aumid = |w: &WinInfo| !app.aumid.is_empty() && w.aumid.eq_ignore_ascii_case(&app.aumid);
    let by_target = |w: &WinInfo| !target.is_empty() && w.exe.to_lowercase() == target;
    let by_name = |w: &WinInfo| {
        let (exe, product) = (norm(file_stem(&w.exe)), norm(&w.product));
        names.iter().any(|n| *n == exe || *n == product)
    };
    let (want, me) = (words(&app.title), norm(&app.title));
    // « Discord » ne prend pas une fenêtre de DiscordCanary.exe, même si son titre finit par « - Discord ».
    let by_title = |w: &WinInfo| {
        let exe = norm(file_stem(&w.exe));
        !want.is_empty() && words(&w.title).windows(want.len()).any(|s| s == want) && !(exe.len() > me.len() && exe.starts_with(&me))
    };
    let shown = |w: &WinInfo| w.visible && !w.cloaked && w.area > 0;
    let tiers: [&dyn Fn(&WinInfo) -> bool; 4] = [&by_aumid, &by_target, &by_name, &by_title];
    for t in tiers {
        let mut v: Vec<&WinInfo> = wins.iter().filter(|w| shown(w) && t(w)).collect();
        if v.is_empty() {
            continue;
        }
        // Applis à plusieurs fenêtres : les petites (fenêtres d'appoint) après les grandes, sinon l'ordre de Z.
        let big = v.iter().map(|w| w.area).max().unwrap_or(0);
        v.sort_by_key(|w| w.area * 4 < big);
        return Found::Windows(v.into_iter().map(|w| w.id).collect());
    }
    // Le titre seul ne prouve pas qu'un processus caché est l'appli.
    if wins.iter().any(|w| !shown(w) && tiers[..3].iter().any(|t| t(w))) { Found::InTray } else { Found::Closed }
}

fn too_few(n: usize) -> String {
    if n == 1 { "Je ne vois qu'un écran".into() } else { format!("Je ne vois que {n} écrans") }
}

/// Écran visé, parmi ceux détectés (principal : celui qui commence en (0,0)).
pub fn pick_monitor(monitors: &[Monitor], screen: Screen) -> Result<Monitor, String> {
    let mut sorted = monitors.to_vec();
    sorted.sort_by_key(|m| (m.area.left, m.area.top));
    let n = sorted.len();
    if n == 0 {
        return Err("aucun écran détecté".into());
    }
    let primary = sorted.iter().position(|m| m.area.left == 0 && m.area.top == 0).unwrap_or(0);
    let i = match screen {
        Screen::Left => 0,
        Screen::Right => n - 1,
        Screen::Primary => primary,
        Screen::Secondary => (0..n).find(|&i| i != primary).ok_or_else(|| too_few(n))?,
        Screen::Number(k) if (1..=n).contains(&k) => k - 1,
        Screen::Number(_) => return Err(too_few(n)),
    };
    Ok(sorted[i])
}

/// Rectangle cible dans la zone de travail ; `size` : taille actuelle de la fenêtre (pour le centrage).
pub fn target_rect(work: Rect, layout: Layout, size: (i32, i32)) -> Rect {
    let (w, h) = (work.right - work.left, work.bottom - work.top);
    let mid = work.left + w / 2;
    match layout {
        Layout::Full => work,
        Layout::LeftHalf => Rect { right: mid, ..work },
        Layout::RightHalf => Rect { left: mid, ..work },
        Layout::Center => {
            let (cw, ch) = (size.0.clamp(1, w), size.1.clamp(1, h));
            let (left, top) = (work.left + (w - cw) / 2, work.top + (h - ch) / 2);
            Rect { left, top, right: left + cw, bottom: top + ch }
        }
    }
}

pub fn screen_label(s: Screen) -> String {
    match s {
        Screen::Left => "l'écran de gauche".into(),
        Screen::Right => "l'écran de droite".into(),
        Screen::Primary => "l'écran principal".into(),
        Screen::Secondary => "l'écran secondaire".into(),
        Screen::Number(n) => format!("l'écran {n}"),
    }
}

fn parse_screen(v: &Value) -> Result<Screen, ToolError> {
    let s = match v {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_lowercase(),
        _ => String::new(),
    };
    Ok(match s.as_str() {
        "gauche" | "left" => Screen::Left,
        "droite" | "right" => Screen::Right,
        "principal" | "primary" => Screen::Primary,
        "secondaire" | "secondary" => Screen::Secondary,
        n => match n.parse::<usize>() {
            Ok(k) if k >= 1 => Screen::Number(k),
            _ => return Err(bad(format!("écran inconnu « {n} » : gauche, droite, principal, secondaire ou un numéro (1 = le plus à gauche)"))),
        },
    })
}

fn parse_layout(s: &str) -> Result<Layout, ToolError> {
    Ok(match s.trim().to_lowercase().as_str() {
        "plein" | "plein écran" | "maximisé" | "full" => Layout::Full,
        "gauche" | "left" => Layout::LeftHalf,
        "droite" | "right" => Layout::RightHalf,
        "centre" | "center" => Layout::Center,
        o => return Err(bad(format!("disposition inconnue « {o} » : plein, gauche, droite ou centre"))),
    })
}

/// Arguments `screen` / `layout` facultatifs ; `None` sans écran. Une disposition sans écran est refusée.
pub fn placement(a: &Value) -> Result<Option<Placement>, ToolError> {
    let layout = match &a["layout"] {
        Value::Null => None,
        Value::String(s) => Some(parse_layout(s)?),
        _ => return Err(bad("disposition : texte attendu")),
    };
    match &a["screen"] {
        Value::Null if layout.is_some() => Err(bad("disposition sans écran : précise aussi « screen »")),
        Value::Null => Ok(None),
        v => Ok(Some(Placement { screen: parse_screen(v)?, layout: layout.unwrap_or(Layout::Full) })),
    }
}

/// Description commune des arguments `screen` et `layout` pour le modèle.
pub fn placement_schema() -> (Value, Value) {
    (
        json!({"type":"string","description":"Écran visé : « gauche », « droite », « principal », « secondaire », ou un numéro « 1 », « 2 »… compté de gauche à droite. Ex. « sur mon écran de gauche » → gauche ; « sur mon deuxième écran » → 2 ; « sur l'autre écran » → secondaire."}),
        json!({"type":"string","enum":["plein","gauche","droite","centre"],"description":"Disposition sur cet écran (défaut : plein = maximisée). « gauche » / « droite » : moitié de l'écran ; « centre » : taille actuelle, centrée. Ex. « sur la moitié droite de l'écran principal » → screen principal, layout droite."}),
    )
}

/// Les appels Win32 (énumération, attente de fenêtre) bloquent : hors du worker async.
pub async fn blocking<T: Send + 'static>(w: &Arc<dyn WindowControl>, f: impl FnOnce(&dyn WindowControl) -> T + Send + 'static) -> Result<T, ToolError> {
    let w = w.clone();
    tokio::task::spawn_blocking(move || f(w.as_ref())).await.map_err(failed)
}

#[derive(Deserialize)]
struct KeyArgs {
    key: String,
}

pub struct AppsFocus {
    pub windows: Arc<dyn WindowControl>,
    pub inventory: Arc<Inventory>,
}
pub struct AppsClose {
    pub windows: Arc<dyn WindowControl>,
    pub inventory: Arc<Inventory>,
}
pub struct AppsMove {
    pub windows: Arc<dyn WindowControl>,
    pub inventory: Arc<Inventory>,
}

fn known(inv: &Inventory, a: &Value) -> Result<(String, String), ToolError> {
    let KeyArgs { key } = parse(a)?;
    inv.resolve(&key).ok_or_else(|| bad(inv.not_found(&key)))
}

fn key_schema() -> Value {
    json!({"type":"object","properties":{"key":{"type":"string","description":"Nom de l'application"}},"required":["key"]})
}

#[async_trait]
impl Tool for AppsFocus {
    fn spec(&self) -> ToolSpec {
        spec("apps.focus", "Met au premier plan une application ouverte de l'inventaire.", key_schema(), Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        known(&self.inventory, a).map(|_| ())
    }
    fn describe(&self, _: &Value) -> ConfirmationText {
        low("Mettre une application au premier plan")
    }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let (key, title) = known(&self.inventory, a)?;
        self.windows.focus(&key, &title).map_err(failed)?;
        Ok(ToolResult { output: json!({"focused": true}), undo: None })
    }
}

#[async_trait]
impl Tool for AppsClose {
    fn spec(&self) -> ToolSpec {
        spec("apps.close", "Ferme les fenêtres d'une application de l'inventaire (confirmation requise).", key_schema(), Permission::Confirm)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        known(&self.inventory, a).map(|_| ())
    }
    fn describe(&self, a: &Value) -> ConfirmationText {
        let key = a["key"].as_str().unwrap_or_default();
        let title = self.inventory.items.read().iter().find(|i| i.key == key).map(|i| i.title.clone()).unwrap_or_default();
        ConfirmationText { summary: format!("Fermer {title}"), details: "Ses fenêtres reçoivent une demande de fermeture : rien n'est tué de force.".into(), risk: Risk::Medium }
    }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let (key, title) = known(&self.inventory, a)?;
        self.windows.close(&key, &title).map_err(failed)?;
        Ok(ToolResult { output: json!({"closed": true}), undo: None })
    }
}

impl AppsMove {
    fn args(&self, a: &Value) -> Result<(String, String, Placement), ToolError> {
        let (key, title) = known(&self.inventory, a)?;
        let p = placement(a)?.ok_or_else(|| bad("écran manquant : précise « screen »"))?;
        Ok((key, title, p))
    }
}

#[async_trait]
impl Tool for AppsMove {
    fn spec(&self) -> ToolSpec {
        let (screen, layout) = placement_schema();
        let schema = json!({"type":"object","properties":{"key":{"type":"string","description":"Nom de l'application déjà ouverte"},"screen":screen,"layout":layout},"required":["key","screen"]});
        spec("apps.move", "Déplace une application déjà ouverte sur un autre écran, sans lui donner le focus. Ex. « mets Discord sur mon écran de droite » → {key: Discord, screen: droite} ; « VS Code sur la moitié gauche de l'écran 2 » → {key: VS Code, screen: 2, layout: gauche}. Pour une application pas encore ouverte : apps.launch avec screen.", schema, Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        self.args(a).map(|_| ())
    }
    fn describe(&self, _: &Value) -> ConfirmationText {
        low("Déplacer une application sur un écran")
    }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let (key, title, p) = self.args(a)?;
        let t = title.clone();
        blocking(&self.windows, move |w| w.place(&key, &t, Some(p), None, true)).await?.map_err(failed)?;
        Ok(ToolResult { output: json!({"moved": true, "message": format!("{title} déplacé sur {}", screen_label(p.screen))}), undo: None })
    }
}

pub fn all(windows: &Arc<dyn WindowControl>, inventory: &Arc<Inventory>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(AppsFocus { windows: windows.clone(), inventory: inventory.clone() }),
        Arc::new(AppsClose { windows: windows.clone(), inventory: inventory.clone() }),
        Arc::new(AppsMove { windows: windows.clone(), inventory: inventory.clone() }),
    ]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::search::{Item, ItemKind};
    use crate::test_util::db;
    use crate::tools::{Origin, Provenance, ToolBroker, ToolCall, ToolOutcome};
    use parking_lot::Mutex;

    /// Faux contrôle des fenêtres : journal partagé (aussi avec un faux `Opener`), réponse de `place` réglable.
    #[derive(Default)]
    pub(crate) struct Fake {
        pub log: Arc<Mutex<Vec<String>>>,
        pub place_err: Option<String>,
        pub focus_refused: bool,
    }
    impl WindowControl for Fake {
        fn focus(&self, k: &str, _: &str) -> Result<(), String> {
            self.log.lock().push(format!("focus {k}"));
            Ok(())
        }
        fn close(&self, k: &str, _: &str) -> Result<(), String> {
            self.log.lock().push(format!("close {k}"));
            Ok(())
        }
        fn before(&self, k: &str, _: &str) -> Before {
            self.log.lock().push(format!("before {k}"));
            Before { windows: vec![1], foreground: Some(9) }
        }
        fn place(&self, k: &str, _: &str, p: Option<Placement>, before: Option<&Before>, keep_focus: bool) -> Result<bool, String> {
            self.log.lock().push(format!("place {k} {p:?} attente={} focus={keep_focus}", before.is_some()));
            match &self.place_err {
                Some(e) => Err(e.clone()),
                None => Ok(!self.focus_refused),
            }
        }
    }

    fn inv() -> Arc<Inventory> {
        let inv = Arc::new(Inventory::default());
        inv.set(vec![Item { kind: ItemKind::App, key: r"C:\m\App.lnk".into(), title: "App".into(), subtitle: String::new() }], 1);
        inv
    }

    #[tokio::test]
    async fn focus_libre_close_sur_carte() {
        let inv = inv();
        let fake = Arc::new(Fake::default());
        let w: Arc<dyn WindowControl> = fake.clone();
        let b = ToolBroker::new(Arc::new(Mutex::new(db())), Arc::new(|| 1_000), all(&w, &inv)).unwrap();
        let call = |tool: &str, key: &str| ToolCall { tool: tool.into(), args: json!({"key": key}), provenance: Provenance::User, origin: Origin::User };
        assert!(matches!(b.call(call("apps.focus", r"C:\m\App.lnk")).await, ToolOutcome::Done { .. }));
        let ToolOutcome::NeedsConfirmation(p) = b.call(call("apps.close", r"C:\m\App.lnk")).await else { panic!() };
        assert_eq!(p.text.summary, "Fermer App");
        assert_eq!(*fake.log.lock(), [r"focus C:\m\App.lnk"]);
        assert!(matches!(b.resolve(p.action_id, true).await, ToolOutcome::Done { .. }));
        assert_eq!(fake.log.lock().len(), 2);
        assert!(matches!(b.call(call("apps.close", r"C:\Windows\notepad.exe")).await, ToolOutcome::Failed { .. }));
        assert_eq!(fake.log.lock().len(), 2);
    }

    #[tokio::test]
    async fn move_place_sans_attente_et_refuse_les_arguments_invalides() {
        let inv = inv();
        let fake = Arc::new(Fake::default());
        let w: Arc<dyn WindowControl> = fake.clone();
        let b = ToolBroker::new(Arc::new(Mutex::new(db())), Arc::new(|| 1_000), all(&w, &inv)).unwrap();
        let call = |args: Value| ToolCall { tool: "apps.move".into(), args, provenance: Provenance::User, origin: Origin::User };
        let out = b.call(call(json!({"key": r"C:\m\App.lnk", "screen": 2, "layout": "droite"}))).await;
        let ToolOutcome::Done { output, .. } = out else { panic!("{out:?}") };
        assert_eq!(output["message"], "App déplacé sur l'écran 2");
        assert_eq!(*fake.log.lock(), [r"place C:\m\App.lnk Some(Placement { screen: Number(2), layout: RightHalf }) attente=false focus=true"]);
        for bad_args in [json!({"key": r"C:\m\App.lnk"}), json!({"key": r"C:\m\App.lnk", "screen": "haut"}), json!({"key": r"C:\m\App.lnk", "screen": 0}), json!({"key": r"C:\m\App.lnk", "screen": "gauche", "layout": "bas"})] {
            assert!(matches!(b.call(call(bad_args.clone())).await, ToolOutcome::Failed { .. }), "{bad_args}");
        }
        assert_eq!(fake.log.lock().len(), 1, "rien n'est déplacé sur des arguments invalides");
        let w: Arc<dyn WindowControl> = Arc::new(Fake { place_err: Some("aucune fenêtre ouverte pour cette application".into()), ..Fake::default() });
        let b = ToolBroker::new(Arc::new(Mutex::new(db())), Arc::new(|| 1_000), all(&w, &inv)).unwrap();
        let out = b.call(call(json!({"key": r"C:\m\App.lnk", "screen": "gauche"}))).await;
        assert!(matches!(&out, ToolOutcome::Failed { error, .. } if error.contains("aucune fenêtre")), "{out:?}");
    }

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }
    /// Écran de 1920×1080 à `x`, barre des tâches de 40 px en bas.
    fn mon(x: i32, y: i32) -> Monitor {
        Monitor { area: r(x, y, x + 1920, y + 1080), work: r(x, y, x + 1920, y + 1040) }
    }

    #[test]
    fn choix_de_l_ecran() {
        let one = [mon(0, 0)];
        for s in [Screen::Left, Screen::Right, Screen::Primary, Screen::Number(1)] {
            assert_eq!(pick_monitor(&one, s), Ok(one[0]));
        }
        assert_eq!(pick_monitor(&one, Screen::Secondary), Err("Je ne vois qu'un écran".into()));
        // Deux écrans, le secondaire à gauche en x négatif (ordre d'énumération quelconque).
        let two = [mon(0, 0), mon(-1920, 0)];
        assert_eq!(pick_monitor(&two, Screen::Left), Ok(two[1]));
        assert_eq!(pick_monitor(&two, Screen::Right), Ok(two[0]));
        assert_eq!(pick_monitor(&two, Screen::Primary), Ok(two[0]));
        assert_eq!(pick_monitor(&two, Screen::Secondary), Ok(two[1]));
        assert_eq!(pick_monitor(&two, Screen::Number(1)), Ok(two[1]));
        assert_eq!(pick_monitor(&two, Screen::Number(2)), Ok(two[0]));
        assert_eq!(pick_monitor(&two, Screen::Number(3)), Err("Je ne vois que 2 écrans".into()));
        assert_eq!(pick_monitor(&two, Screen::Number(0)), Err("Je ne vois que 2 écrans".into()));
        // Trois écrans, principal au milieu.
        let three = [mon(1920, 0), mon(0, 0), mon(-1920, 0)];
        assert_eq!(pick_monitor(&three, Screen::Left), Ok(three[2]));
        assert_eq!(pick_monitor(&three, Screen::Right), Ok(three[0]));
        assert_eq!(pick_monitor(&three, Screen::Secondary), Ok(three[2]), "premier non principal de gauche à droite");
        assert_eq!(pick_monitor(&three, Screen::Number(2)), Ok(three[1]));
        assert!(pick_monitor(&[], Screen::Left).is_err());
    }

    #[test]
    fn rectangles_cibles() {
        let w = mon(-1920, 0).work;
        assert_eq!(target_rect(w, Layout::Full, (800, 600)), w);
        assert_eq!(target_rect(w, Layout::LeftHalf, (800, 600)), r(-1920, 0, -960, 1040));
        assert_eq!(target_rect(w, Layout::RightHalf, (800, 600)), r(-960, 0, 0, 1040));
        assert_eq!(target_rect(w, Layout::Center, (800, 600)), r(-1920 + 560, 220, -1920 + 1360, 820));
        assert_eq!(target_rect(w, Layout::Center, (5000, 5000)), w, "plus grande que l'écran : ramenée à la zone de travail");
    }

    #[test]
    fn fenetre_nouvelle_ou_reprise() {
        assert_eq!(choose_window(&[1], &[1, 2], 0), Some(2));
        assert_eq!(choose_window(&[1], &[1], 500), None, "on attend encore une nouvelle fenêtre");
        assert_eq!(choose_window(&[1], &[1], REUSE_AFTER_MS), Some(1), "instance unique : sa fenêtre existante");
        assert_eq!(choose_window(&[], &[], 10_000), None);
    }

    fn w(id: isize, exe: &str, aumid: &str, title: &str) -> WinInfo {
        let product = file_stem(exe).to_string();
        WinInfo { id, pid: id as u32, exe: exe.into(), product, aumid: aumid.into(), title: title.into(), visible: true, cloaked: false, area: 1920 * 1080, ..Default::default() }
    }
    const DISCORD: &str = r"C:\Users\u\AppData\Local\Discord\app-1.0.9270\Discord.exe";
    const CANARY: &str = r"C:\Users\u\AppData\Local\DiscordCanary\app-1.0.1\DiscordCanary.exe";
    const SPOTIFY: &str = r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.301.234.0_x64__zpdnekdrzrea0\Spotify.exe";

    fn discord_lnk() -> AppHints {
        AppHints { title: "Discord".into(), aumid: String::new(), target: r"C:\Users\u\AppData\Local\Discord\Update.exe".into(), args: "--processStart Discord.exe".into() }
    }

    #[test]
    fn discord_lance_par_update_exe() {
        let wins = [w(1, CANARY, "", "Amis - Discord"), w(2, DISCORD, "", "Amis - Discord"), w(3, r"C:\x\Code.exe", "", "Discord.rs - Code")];
        assert_eq!(find_app_windows(&wins, &discord_lnk()), Found::Windows(vec![2]), "par l'argument --processStart, jamais Canary");
        // Raccourci illisible : le nom de l'appli suffit encore (exe Discord.exe), sans prendre Canary.
        assert_eq!(find_app_windows(&wins, &AppHints::from_key(r"C:\m\Discord.url", "Discord")), Found::Windows(vec![2]));
        let canary = AppHints { title: "Discord Canary".into(), target: r"C:\Users\u\AppData\Local\DiscordCanary\Update.exe".into(), args: "--processStart DiscordCanary.exe".into(), ..Default::default() };
        assert_eq!(find_app_windows(&wins, &canary), Found::Windows(vec![1]));
        // AUMID déclaré par la fenêtre : prioritaire.
        let wins = [w(1, CANARY, "com.squirrel.DiscordCanary.DiscordCanary", "Discord"), w(2, DISCORD, "com.squirrel.Discord.Discord", "Discord")];
        assert_eq!(find_app_windows(&wins, &AppHints { aumid: "com.squirrel.Discord.Discord".into(), ..discord_lnk() }), Found::Windows(vec![2]));
    }

    #[test]
    fn discord_dans_la_zone_de_notification() {
        let hidden = WinInfo { visible: false, ..w(2, DISCORD, "", "Discord") };
        assert_eq!(find_app_windows(std::slice::from_ref(&hidden), &discord_lnk()), Found::InTray);
        // Une fenêtre masquée par DWM (autre bureau, suspendue) n'est pas « affichée » non plus.
        assert_eq!(find_app_windows(&[WinInfo { cloaked: true, ..w(2, DISCORD, "", "Discord") }], &discord_lnk()), Found::InTray);
        assert_eq!(find_app_windows(&[], &discord_lnk()), Found::Closed);
        // Fenêtre cachée d'un autre programme dont seul le titre correspond : rien n'indique que l'appli tourne.
        assert_eq!(find_app_windows(&[WinInfo { visible: false, ..w(5, r"C:\x\Other.exe", "", "Discord") }], &discord_lnk()), Found::Closed);
    }

    #[test]
    fn spotify_du_store_titre_du_morceau() {
        let id = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
        let app = AppHints::from_key(&format!(r"shell:AppsFolder\{id}"), "Spotify");
        assert_eq!(app.aumid, id);
        let wins = [w(1, r"C:\x\Code.exe", "", "Spotify - notes"), w(2, SPOTIFY, id, "Daft Punk - One More Time")];
        assert_eq!(find_app_windows(&wins, &app), Found::Windows(vec![2]));
        // Sans AUMID lisible : l'exécutable Spotify.exe ↔ « Spotify ».
        let wins = [w(1, r"C:\x\Code.exe", "", "Spotify - notes"), w(2, SPOTIFY, "", "Daft Punk - One More Time")];
        assert_eq!(find_app_windows(&wins, &app), Found::Windows(vec![2]));
    }

    #[test]
    fn electron_sans_aumid_et_plusieurs_fenetres() {
        // Slack : lanceur Squirrel, plusieurs processus, une petite fenêtre d'appoint plus récente que la principale.
        let app = AppHints { title: "Slack".into(), target: r"C:\u\AppData\Local\slack\Update.exe".into(), args: "--processStart slack.exe".into(), ..Default::default() };
        let exe = r"C:\u\AppData\Local\slack\app-4.0\slack.exe";
        let wins = [WinInfo { area: 300 * 200, ..w(7, exe, "", "Huddle") }, w(8, exe, "", "Slack | général"), WinInfo { visible: false, ..w(9, exe, "", "") }];
        assert_eq!(find_app_windows(&wins, &app), Found::Windows(vec![8, 7]));
        // Produit déclaré dans l'exécutable, nom de fichier différent.
        let wins = [WinInfo { product: "GitHub Desktop".into(), ..w(3, r"C:\u\GitHubDesktop\app-3\GitHubDesktop.exe", "", "GitHub Desktop") }];
        let gh = AppHints { title: "GitHub Desktop".into(), target: r"C:\u\GitHubDesktop\Update.exe".into(), ..Default::default() };
        assert_eq!(find_app_windows(&wins, &gh), Found::Windows(vec![3]));
    }

    #[test]
    fn cible_puis_titre_en_dernier_recours() {
        let app = AppHints { title: "VS Code".into(), target: r"C:\x\Code.exe".into(), ..Default::default() };
        let wins = [w(1, r"C:\y\Other.exe", "", "VS Code astuces"), w(2, r"C:\X\code.exe", "", "Oniris - Visual Studio Code")];
        assert_eq!(find_app_windows(&wins, &app), Found::Windows(vec![2]), "la cible du raccourci avant le titre");
        // Jeu .url : exécutable inconnu, titre « Rocket League (64-bit…) ».
        let rl = AppHints::from_key(r"C:\Bureau\Rocket League.url", "Rocket League");
        let wins = [w(4, "", "", "Rocket League (64-bit, DX11, Cooked)"), w(5, "", "", "Rocket Leaguers fan club")];
        assert_eq!(find_app_windows(&wins, &rl), Found::Windows(vec![4]));
        assert_eq!(find_app_windows(&[w(5, "", "", "Rocketleague")], &rl), Found::Closed);
    }

    #[test]
    fn arguments_de_placement() {
        assert_eq!(placement(&json!({})), Ok(None));
        assert_eq!(placement(&json!({"screen": "Gauche"})), Ok(Some(Placement { screen: Screen::Left, layout: Layout::Full })));
        assert_eq!(placement(&json!({"screen": "2", "layout": "centre"})), Ok(Some(Placement { screen: Screen::Number(2), layout: Layout::Center })));
        assert_eq!(placement(&json!({"screen": "secondaire", "layout": "gauche"})), Ok(Some(Placement { screen: Screen::Secondary, layout: Layout::LeftHalf })));
        assert!(placement(&json!({"layout": "gauche"})).is_err(), "disposition sans écran");
        assert!(placement(&json!({"screen": "haut"})).is_err());
        assert!(placement(&json!({"screen": true})).is_err());
    }
}
