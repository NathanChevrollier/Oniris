//! Liste des fenêtres ouvertes (comme la barre des tâches) et espaces de travail : disposition des fenêtres
//! (applis, écran, position, état) enregistrée sous un nom (table `workspaces`, migration 21), puis restaurée.
//! Tout le choix des fenêtres est pur (testé ici) ; les appels Win32 vivent dans src-tauri (`WindowControl`).
pub mod tools;

use crate::apps::Inventory;
use crate::general::windows::{find_app_windows, monitor_rank, AppHints, Found, Monitor, Spot, WinInfo, WinState, WindowControl};
use crate::search::ItemKind;
use crate::CoreError;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

pub const MAX_WORKSPACES: usize = 20;
pub const MAX_NAME: usize = 40;
const APP_FRAME_HOST: &str = "applicationframehost.exe";
/// Fenêtres du système que la barre des tâches ne montre pas.
const SYSTEM_TITLES: [&str; 3] = ["Program Manager", "Windows Input Experience", "Microsoft Text Input Application"];

/// Fenêtres de la liste : affichées, avec un titre, hors fenêtres système (une réduite garde sa pastille).
pub fn taskbar_windows(wins: &[WinInfo]) -> Vec<&WinInfo> {
    let title = |w: &&WinInfo| !w.title.trim().is_empty() && !SYSTEM_TITLES.contains(&w.title.as_str());
    wins.iter().filter(|w| w.visible && !w.cloaked && (w.area > 0 || w.state == WinState::Min)).filter(title).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupWin {
    pub id: isize,
    pub title: String,
    pub state: WinState,
    pub foreground: bool,
}

/// Fenêtres d'une même application. `key` : source de l'icône (exe, ou AppID pour les applis du Store).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppGroup {
    pub key: String,
    pub name: String,
    pub windows: Vec<GroupWin>,
}

fn file_stem(path: &str) -> &str {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

/// Fenêtres regroupées par application, par ordre alphabétique (la liste ne saute pas quand l'ordre de Z change).
pub fn group_windows(wins: &[WinInfo]) -> Vec<AppGroup> {
    let mut groups: Vec<AppGroup> = vec![];
    for w in taskbar_windows(wins) {
        let store = w.exe.to_lowercase().ends_with(APP_FRAME_HOST) && !w.aumid.is_empty();
        let key = if store { format!("{}{}", crate::apps::APPS_FOLDER, w.aumid) } else { w.exe.clone() }.to_lowercase();
        let win = GroupWin { id: w.id, title: w.title.clone(), state: w.state, foreground: w.foreground };
        match groups.iter_mut().find(|g| g.key == key) {
            Some(g) => g.windows.push(win),
            None => {
                let name = [w.product.as_str(), file_stem(&w.exe), w.title.as_str()].into_iter().find(|n| !n.trim().is_empty()).unwrap_or_default();
                groups.push(AppGroup { key, name: name.trim().to_string(), windows: vec![win] });
            }
        }
    }
    groups.sort_by_key(|g| g.name.to_lowercase());
    for g in &mut groups {
        g.windows.sort_by_key(|w| w.id);
    }
    groups
}

/// Une fenêtre d'un espace : application de l'inventaire (`key`, `title`) et où la poser.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WsWindow {
    pub key: String,
    pub title: String,
    #[serde(flatten)]
    pub spot: Spot,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Capture {
    pub windows: Vec<WsWindow>,
    /// Fenêtres de la liste qu'aucune application de l'inventaire ne revendique.
    pub ignored: usize,
}

/// Fenêtres ouvertes rattachées aux applications de l'inventaire. D'abord les indices solides (AppID, exécutable
/// du raccourci), puis seulement pour les restantes le nom et le titre : « Code » ne vole pas « Visual Studio Code ».
pub fn capture(wins: &[WinInfo], apps: &[(String, AppHints)], monitors: &[Monitor]) -> Capture {
    let mut rest: Vec<WinInfo> = taskbar_windows(wins).into_iter().cloned().collect();
    let mut found: Vec<(&(String, AppHints), Vec<WinInfo>)> = vec![];
    for strong in [true, false] {
        for app in apps {
            let hints = if strong { AppHints { title: String::new(), ..app.1.clone() } } else { app.1.clone() };
            let Found::Windows(ids) = find_app_windows(&rest, &hints) else { continue };
            let mine: Vec<WinInfo> = ids.iter().filter_map(|id| rest.iter().find(|w| w.id == *id).cloned()).collect();
            rest.retain(|w| !ids.contains(&w.id));
            found.push((app, mine));
        }
    }
    let mut sorted = monitors.to_vec();
    sorted.sort_by_key(|m| (m.area.left, m.area.top));
    let windows = found
        .into_iter()
        .flat_map(|((key, hints), ws)| ws.into_iter().map(move |w| (key, hints, w)))
        .map(|(key, hints, w)| {
            let rank = monitor_rank(&sorted, w.rect);
            let work = sorted.get(rank - 1).map_or(w.rect, |m| m.work);
            WsWindow { key: key.clone(), title: hints.title.clone(), spot: Spot::of(rank, w.rect, work, w.state) }
        })
        .collect();
    Capture { windows, ignored: rest.len() }
}

/// Relevé de l'état actuel (bloquant : énumère les fenêtres et lit les raccourcis).
pub fn snapshot(windows: &dyn WindowControl, inventory: &Inventory) -> Capture {
    let apps: Vec<(String, AppHints)> = inventory.items.read().iter().filter(|i| i.kind == ItemKind::App).map(|i| (i.key.clone(), windows.hints(&i.key, &i.title))).collect();
    capture(&windows.list(), &apps, &windows.monitors())
}

/// Fenêtres d'un espace par application (ordre de première apparition) : clé, titre, emplacements.
pub fn by_app(ws: &[WsWindow]) -> Vec<(String, String, Vec<Spot>)> {
    let mut out: Vec<(String, String, Vec<Spot>)> = vec![];
    for w in ws {
        match out.iter_mut().find(|(k, ..)| *k == w.key) {
            Some((.., spots)) => spots.push(w.spot),
            None => out.push((w.key.clone(), w.title.clone(), vec![w.spot])),
        }
    }
    out
}

/// Titres des applications d'un espace, sans doublon.
pub fn app_names(ws: &[WsWindow]) -> Vec<String> {
    by_app(ws).into_iter().map(|(_, t, _)| t).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub windows: Vec<WsWindow>,
}

fn clean(name: &str) -> Result<String, CoreError> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME {
        return Err(CoreError::Invalid(format!("nom d'espace : 1 à {MAX_NAME} caractères")));
    }
    Ok(n.to_string())
}

pub fn list(c: &Connection) -> Result<Vec<Workspace>, CoreError> {
    let mut st = c.prepare("SELECT id, name, windows FROM workspaces ORDER BY name")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)))?;
    // Un JSON illisible (base modifiée à la main) donne un espace vide plutôt qu'une liste inutilisable.
    rows.map(|r| r.map(|(id, name, json)| Workspace { id, name, windows: serde_json::from_str(&json).unwrap_or_default() }).map_err(Into::into)).collect()
}

/// Espace de ce nom (sans casse ni accents), sinon le seul dont le nom le contient.
pub fn find(c: &Connection, query: &str) -> Result<Option<Workspace>, CoreError> {
    let q = crate::when::norm(query);
    let mut named: Vec<Workspace> = list(c)?.into_iter().filter(|w| !q.is_empty() && crate::when::norm(&w.name).contains(&q)).collect();
    if let Some(i) = named.iter().position(|w| crate::when::norm(&w.name) == q) {
        return Ok(Some(named.swap_remove(i)));
    }
    Ok(if named.len() == 1 { named.pop() } else { None })
}

/// Enregistre (ou remplace, même nom) un espace.
pub fn save(c: &Connection, name: &str, windows: &[WsWindow], now_ms: i64) -> Result<Workspace, CoreError> {
    let name = clean(name)?;
    if windows.is_empty() {
        return Err(CoreError::Invalid("aucune fenêtre à enregistrer".into()));
    }
    let json = serde_json::to_string(windows).map_err(|e| CoreError::Invalid(e.to_string()))?;
    let exists: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE name = ?1)", [&name], |r| r.get(0))?;
    if !exists && list(c)?.len() >= MAX_WORKSPACES {
        return Err(CoreError::Invalid(format!("{MAX_WORKSPACES} espaces au plus")));
    }
    c.execute(
        "INSERT INTO workspaces(name, windows, created_ms) VALUES (?1, ?2, ?3) ON CONFLICT(name) DO UPDATE SET windows = excluded.windows",
        params![name, json, now_ms],
    )?;
    let id = c.query_row("SELECT id FROM workspaces WHERE name = ?1", [&name], |r| r.get(0))?;
    Ok(Workspace { id, name, windows: windows.to_vec() })
}

pub fn rename(c: &Connection, id: i64, name: &str) -> Result<(), CoreError> {
    let name = clean(name)?;
    let taken: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM workspaces WHERE name = ?1 AND id <> ?2)", params![name, id], |r| r.get(0))?;
    if taken {
        return Err(CoreError::Invalid(format!("« {name} » existe déjà")));
    }
    c.execute("UPDATE workspaces SET name = ?1 WHERE id = ?2", params![name, id])?;
    Ok(())
}

pub fn delete(c: &Connection, id: i64) -> Result<bool, CoreError> {
    Ok(c.execute("DELETE FROM workspaces WHERE id = ?1", [id])? > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::general::windows::Rect;
    use crate::test_util::db;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }
    fn mon(left: i32, w: i32) -> Monitor {
        Monitor { area: r(left, 0, left + w, 1080), work: r(left, 0, left + w, 1040) }
    }
    fn win(id: isize, exe: &str, title: &str, rect: Rect) -> WinInfo {
        let area = i64::from((rect.right - rect.left) * (rect.bottom - rect.top));
        WinInfo { id, pid: id as u32, exe: exe.into(), product: file_stem(exe).into(), title: title.into(), visible: true, area, rect, ..Default::default() }
    }
    const CODE: &str = r"C:\Apps\Code.exe";
    const DISCORD: &str = r"C:\Apps\Discord.exe";

    #[test]
    fn la_liste_exclut_le_systeme_les_invisibles_et_les_sans_titre() {
        let big = r(0, 0, 800, 600);
        let wins = [
            win(1, CODE, "main.rs - Code", big),
            WinInfo { cloaked: true, ..win(2, DISCORD, "Discord", big) },
            WinInfo { visible: false, ..win(3, DISCORD, "Discord", big) },
            win(4, DISCORD, "  ", big),
            win(5, r"C:\Windows\explorer.exe", "Program Manager", big),
            WinInfo { state: WinState::Min, area: 0, ..win(6, DISCORD, "Discord", big) },
            WinInfo { area: 0, ..win(7, DISCORD, "Fantôme", big) },
        ];
        let ids: Vec<isize> = taskbar_windows(&wins).iter().map(|w| w.id).collect();
        assert_eq!(ids, [1, 6]);
    }

    #[test]
    fn regroupe_par_application_sans_sauter() {
        let big = r(0, 0, 800, 600);
        let store = WinInfo { aumid: "Spotify.App".into(), ..win(9, r"C:\Windows\System32\ApplicationFrameHost.exe", "Spotify", big) };
        let wins = [win(3, DISCORD, "Discord | #général", big), win(1, CODE, "a.rs", big), win(2, CODE, "b.rs", big), store];
        let g = group_windows(&wins);
        let names: Vec<&str> = g.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["ApplicationFrameHost", "Code", "Discord"]);
        assert_eq!(g[0].key, r"shell:appsfolder\spotify.app");
        assert_eq!(g[1].windows.iter().map(|w| w.id).collect::<Vec<_>>(), [1, 2]);
        let rev = [wins[3].clone(), wins[2].clone(), wins[1].clone(), wins[0].clone()];
        assert_eq!(group_windows(&rev), g, "l'ordre de Z ne change pas la liste");
    }

    #[test]
    fn rang_d_ecran_et_position_relative() {
        let ms = [mon(1920, 1920), mon(0, 1920)];
        assert_eq!(monitor_rank(&ms, r(100, 100, 900, 700)), 1);
        assert_eq!(monitor_rank(&ms, r(2000, 0, 3000, 600)), 2);
        assert_eq!(monitor_rank(&ms, r(1800, 0, 2300, 500)), 2, "le plus de surface gagne");
        assert_eq!(monitor_rank(&ms, r(1500, 0, 2000, 500)), 1);
        assert_eq!(monitor_rank(&ms, r(9000, 0, 9100, 100)), 1);
        let work = ms[0].work;
        let s = Spot::of(2, r(2880, 520, 3840, 1040), work, WinState::Normal);
        assert_eq!((s.x, s.y, s.w, s.h), (500, 500, 500, 500));
        assert_eq!(s.rect(work), r(2880, 520, 3840, 1040));
        assert_eq!(Spot::of(1, work, work, WinState::Max).rect(work), work);
    }

    fn apps() -> Vec<(String, AppHints)> {
        let app = |key: &str, title: &str, target: &str| (key.to_string(), AppHints { title: title.into(), target: target.into(), ..Default::default() });
        // « Code » est avant « Visual Studio Code » : il ne doit pas lui prendre sa fenêtre par le titre.
        vec![app("code.lnk", "Code", ""), app("vsc.lnk", "Visual Studio Code", CODE), app("discord.lnk", "Discord", DISCORD)]
    }

    #[test]
    fn capture_rattache_les_fenetres_aux_applis_et_compte_les_inconnues() {
        let ms = [mon(0, 1920), mon(1920, 1920)];
        let wins = [
            win(1, CODE, "main.rs - Visual Studio Code", r(0, 0, 960, 1040)),
            win(2, DISCORD, "Discord", r(2000, 100, 2960, 600)),
            WinInfo { state: WinState::Max, ..win(3, DISCORD, "Discord | autre", r(1920, 0, 3840, 1040)) },
            win(4, r"C:\Apps\Inconnu.exe", "Autre chose", r(0, 0, 100, 100)),
        ];
        let c = capture(&wins, &apps(), &ms);
        assert_eq!(c.ignored, 1);
        let keys: Vec<(&str, usize, WinState)> = c.windows.iter().map(|w| (w.key.as_str(), w.spot.screen, w.spot.state)).collect();
        assert_eq!(keys, [("vsc.lnk", 1, WinState::Normal), ("discord.lnk", 2, WinState::Max), ("discord.lnk", 2, WinState::Normal)]);
        assert_eq!((c.windows[0].spot.w, c.windows[0].spot.h), (500, 1000));
        let groups = by_app(&c.windows);
        assert_eq!(groups.iter().map(|(k, _, s)| (k.as_str(), s.len())).collect::<Vec<_>>(), [("vsc.lnk", 1), ("discord.lnk", 2)]);
        assert_eq!(app_names(&c.windows), ["Visual Studio Code", "Discord"]);
    }

    fn one(key: &str) -> Vec<WsWindow> {
        vec![WsWindow { key: key.into(), title: "App".into(), spot: Spot { screen: 1, x: 0, y: 0, w: 500, h: 1000, state: WinState::Normal } }]
    }

    #[test]
    fn stockage_remplace_renomme_supprime_et_retrouve() {
        let c = db();
        let dev = save(&c, " Dev ", &one("a.lnk"), 1).unwrap();
        assert_eq!(dev.name, "Dev");
        let again = save(&c, "dev", &one("b.lnk"), 2).unwrap();
        assert_eq!(again.id, dev.id, "même nom (sans casse) : remplacé");
        assert_eq!(list(&c).unwrap().len(), 1);
        assert_eq!(list(&c).unwrap()[0].windows[0].key, "b.lnk");
        let jeu = save(&c, "Mode jeu", &one("c.lnk"), 3).unwrap();
        assert_eq!(find(&c, "mode jeux").unwrap(), None);
        assert_eq!(find(&c, "JEU").unwrap().unwrap().id, jeu.id);
        assert_eq!(find(&c, "Dev").unwrap().unwrap().id, dev.id);
        assert!(rename(&c, jeu.id, "dev").is_err(), "nom déjà pris");
        rename(&c, jeu.id, "Détente").unwrap();
        assert_eq!(find(&c, "detente").unwrap().unwrap().id, jeu.id);
        assert!(delete(&c, jeu.id).unwrap() && !delete(&c, jeu.id).unwrap());
        assert!(save(&c, "", &one("a"), 1).is_err() && save(&c, "x", &[], 1).is_err());
        assert!(save(&c, &"x".repeat(MAX_NAME + 1), &one("a"), 1).is_err());
    }

    #[test]
    fn plafond_d_espaces() {
        let c = db();
        for i in 0..MAX_WORKSPACES {
            save(&c, &format!("e{i}"), &one("a"), 1).unwrap();
        }
        assert!(save(&c, "de trop", &one("a"), 1).is_err());
        save(&c, "E0", &one("z"), 2).unwrap();
    }
}
