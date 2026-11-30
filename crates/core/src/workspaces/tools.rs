//! Outils `workspace.save`, `.restore`, `.list` (libres) et `.delete` (confirmation).
use super::{app_names, by_app, delete, find, list, save, snapshot};
use crate::apps::tools::start;
use crate::apps::Inventory;
use crate::general::windows::{blocking, WindowControl};
use crate::launch::Opener;
use crate::time_util::now_ms;
use crate::tools::helpers::{bad, failed, low, parse, spec};
use crate::tools::{ConfirmationText, Permission, Risk, Tool, ToolError, ToolResult, ToolSpec};
use crate::Db;
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Save { pub db: Db, pub windows: Arc<dyn WindowControl>, pub inventory: Arc<Inventory> }
pub struct Restore { pub db: Db, pub windows: Arc<dyn WindowControl>, pub inventory: Arc<Inventory>, pub opener: Arc<dyn Opener> }
pub struct List { pub db: Db }
pub struct Delete { pub db: Db }

#[derive(Deserialize)]
struct NameArgs {
    name: String,
}

fn name_schema(what: &str) -> Value {
    json!({"type":"object","properties":{"name":{"type":"string","description":what}},"required":["name"]})
}

/// Relève la disposition actuelle et l'enregistre sous `name` (hors du fil async : Win32 et lecture des raccourcis).
pub async fn save_current(db: &Db, windows: &Arc<dyn WindowControl>, inventory: &Arc<Inventory>, name: &str) -> Result<(super::Workspace, usize), ToolError> {
    let inv = inventory.clone();
    let cap = blocking(windows, move |w| snapshot(w, &inv)).await?;
    let ws = save(&db.lock(), name, &cap.windows, now_ms()).map_err(failed)?;
    Ok((ws, cap.ignored))
}

#[async_trait]
impl Tool for Save {
    fn spec(&self) -> ToolSpec {
        spec("workspace.save", "Enregistre la disposition actuelle des fenêtres (applications, écran, position, taille, état) sous un nom d'espace de travail, en remplaçant celui du même nom. Ex. « enregistre cet espace sous Dev » → {name: Dev}.", name_schema("Nom de l'espace"), Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        parse::<NameArgs>(a).map(|_| ())
    }
    fn describe(&self, _: &Value) -> ConfirmationText {
        low("Enregistrer l'espace de travail")
    }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let NameArgs { name } = parse(a)?;
        let (ws, ignored) = save_current(&self.db, &self.windows, &self.inventory, &name).await?;
        let more = if ignored > 0 { format!(" ({ignored} fenêtre(s) d'applications inconnues ignorée(s))") } else { String::new() };
        let message = format!("Espace « {} » enregistré : {} fenêtre(s){more}", ws.name, ws.windows.len());
        Ok(ToolResult { output: json!({"saved": ws.name, "windows": ws.windows.len(), "ignored": ignored, "message": message}), undo: None })
    }
}

#[async_trait]
impl Tool for Restore {
    fn spec(&self) -> ToolSpec {
        spec("workspace.restore", "Restaure un espace de travail enregistré : lance les applications manquantes et replace leurs fenêtres (écran, position, taille, état). Ex. « mets-moi en mode Dev », « restaure l'espace Streaming » → {name: Dev}.", name_schema("Nom de l'espace (voir workspace.list)"), Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        parse::<NameArgs>(a).map(|_| ())
    }
    fn describe(&self, _: &Value) -> ConfirmationText {
        low("Restaurer un espace de travail")
    }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let NameArgs { name } = parse(a)?;
        let found = find(&self.db.lock(), &name).map_err(failed)?;
        let ws = found.ok_or_else(|| bad(format!("espace « {name} » introuvable (voir workspace.list)")))?;
        // Phase 1 : tout lancer d'abord, les applications démarrent ensemble ; phase 2 : attendre et placer.
        let (mut jobs, mut problems, mut launched) = (vec![], vec![], 0);
        for (key, title, spots) in by_app(&ws.windows) {
            let Some((k, t)) = self.inventory.resolve(&key).or_else(|| self.inventory.resolve(&title)) else {
                problems.push(format!("{title} : introuvable dans les applications"));
                continue;
            };
            let (k2, t2) = (k.clone(), t.clone());
            let open = blocking(&self.windows, move |w| !w.before(&k2, &t2).windows.is_empty()).await?;
            if !open {
                match start(self.opener.as_ref(), &self.inventory, &k) {
                    Ok(()) => launched += 1,
                    Err(e) => {
                        problems.push(format!("{t} : {e}"));
                        continue;
                    }
                }
            }
            jobs.push((k, t, spots, !open));
        }
        let mut placed = 0;
        for (k, t, spots, wait) in jobs {
            let t2 = t.clone();
            match blocking(&self.windows, move |w| w.arrange(&k, &t2, &spots, wait)).await? {
                Ok(n) => placed += n,
                Err(e) => problems.push(format!("{t} : {e}")),
            }
        }
        let mut message = format!("Espace « {} » restauré : {placed} fenêtre(s) placée(s), {launched} application(s) lancée(s)", ws.name);
        if !problems.is_empty() {
            message.push_str(&format!(". Problèmes : {}", problems.join(" ; ")));
        }
        Ok(ToolResult { output: json!({"restored": ws.name, "placed": placed, "launched": launched, "problems": problems, "message": message}), undo: None })
    }
}

#[async_trait]
impl Tool for List {
    fn spec(&self) -> ToolSpec {
        spec("workspace.list", "Liste les espaces de travail enregistrés (nom et applications).", json!({"type":"object","properties":{}}), Permission::Free)
    }
    fn describe(&self, _: &Value) -> ConfirmationText {
        low("Lister les espaces de travail")
    }
    async fn run(&self, _: &Value) -> Result<ToolResult, ToolError> {
        let l = list(&self.db.lock()).map_err(failed)?;
        let out: Vec<Value> = l.iter().map(|w| json!({"name": w.name, "windows": w.windows.len(), "apps": app_names(&w.windows)})).collect();
        Ok(ToolResult { output: json!(out), undo: None })
    }
}

#[async_trait]
impl Tool for Delete {
    fn spec(&self) -> ToolSpec {
        spec("workspace.delete", "Supprime un espace de travail enregistré (confirmation requise).", name_schema("Nom de l'espace"), Permission::Confirm)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        parse::<NameArgs>(a).map(|_| ())
    }
    fn describe(&self, a: &Value) -> ConfirmationText {
        let name = a["name"].as_str().unwrap_or_default();
        ConfirmationText { summary: format!("Supprimer l'espace « {name} »"), details: "Sa disposition enregistrée est perdue ; aucune fenêtre n'est touchée.".into(), risk: Risk::Low }
    }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let NameArgs { name } = parse(a)?;
        let found = find(&self.db.lock(), &name).map_err(failed)?;
        let ws = found.ok_or_else(|| bad(format!("espace « {name} » introuvable")))?;
        delete(&self.db.lock(), ws.id).map_err(failed)?;
        Ok(ToolResult { output: json!({"deleted": ws.name}), undo: None })
    }
}

pub fn all(db: &Db, windows: &Arc<dyn WindowControl>, inventory: &Arc<Inventory>, opener: &Arc<dyn Opener>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(Save { db: db.clone(), windows: windows.clone(), inventory: inventory.clone() }),
        Arc::new(Restore { db: db.clone(), windows: windows.clone(), inventory: inventory.clone(), opener: opener.clone() }),
        Arc::new(List { db: db.clone() }),
        Arc::new(Delete { db: db.clone() }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::general::windows::{AppHints, Before, Monitor, Placement, Rect, Spot, WinInfo, WinState};
    use crate::search::{Item, ItemKind};
    use crate::test_util::db;
    use crate::tools::{Origin, Provenance, ToolBroker, ToolCall, ToolOutcome};
    use parking_lot::Mutex;
    use std::path::Path;

    /// Faux Windows : une fenêtre de VS Code ouverte au départ ; journal des lancements et des poses.
    struct Fake {
        log: Arc<Mutex<Vec<String>>>,
        open: bool,
    }
    impl WindowControl for Fake {
        fn focus(&self, _: &str, _: &str) -> Result<(), String> {
            panic!("jamais de focus");
        }
        fn close(&self, _: &str, _: &str) -> Result<(), String> {
            panic!("jamais de fermeture");
        }
        fn before(&self, k: &str, _: &str) -> Before {
            Before { windows: if self.open && k.contains("Code") { vec![1] } else { vec![] }, foreground: None }
        }
        fn place(&self, _: &str, _: &str, _: Option<Placement>, _: Option<&Before>, _: bool) -> Result<bool, String> {
            panic!("pas de placement simple");
        }
        fn list(&self) -> Vec<WinInfo> {
            let rect = Rect { left: 0, top: 0, right: 960, bottom: 1040 };
            vec![WinInfo { id: 1, exe: r"C:\Apps\Code.exe".into(), title: "x - VS Code".into(), visible: true, area: 960 * 1040, rect, state: WinState::Normal, ..Default::default() }]
        }
        fn monitors(&self) -> Vec<Monitor> {
            let r = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };
            vec![Monitor { area: r, work: r }]
        }
        fn hints(&self, k: &str, t: &str) -> AppHints {
            AppHints { title: t.into(), target: if k.contains("Code") { r"C:\Apps\Code.exe".into() } else { String::new() }, ..Default::default() }
        }
        fn arrange(&self, k: &str, _: &str, spots: &[Spot], wait: bool) -> Result<usize, String> {
            self.log.lock().push(format!("arrange {k} {} attente={wait}", spots.len()));
            Ok(spots.len())
        }
    }

    struct LogOpener(Arc<Mutex<Vec<String>>>);
    impl Opener for LogOpener {
        fn open_path(&self, p: &Path) {
            self.0.lock().push(format!("open {}", p.to_string_lossy()));
        }
        fn open_url(&self, _: &str) {}
        fn spawn_detached(&self, _: &str, _: &[String], _: Option<&Path>) -> std::io::Result<()> {
            Ok(())
        }
    }

    async fn call(b: &ToolBroker, tool: &str, args: Value) -> ToolOutcome {
        b.call(ToolCall { tool: tool.into(), args, provenance: Provenance::User, origin: Origin::User }).await
    }

    #[tokio::test]
    async fn enregistre_puis_restaure_en_lancant_les_applis_manquantes() {
        // Même base pour le courtier et les outils : on la fournit explicitement.
        let database: Db = Arc::new(Mutex::new(db()));
        let log = Arc::new(Mutex::new(vec![]));
        let inv = Arc::new(Inventory::default());
        let item = |k: &str, t: &str| Item { kind: ItemKind::App, key: k.into(), title: t.into(), subtitle: String::new() };
        inv.set(vec![item(r"C:\m\Code.lnk", "VS Code"), item(r"C:\m\Discord.lnk", "Discord")], 1);
        let run = |open: bool| {
            let w: Arc<dyn WindowControl> = Arc::new(Fake { log: log.clone(), open });
            let opener: Arc<dyn Opener> = Arc::new(LogOpener(log.clone()));
            ToolBroker::new(database.clone(), Arc::new(|| 1_000), all(&database, &w, &inv, &opener)).unwrap()
        };
        let b = run(true);
        let ToolOutcome::Done { output, .. } = call(&b, "workspace.save", json!({"name": "Dev"})).await else { panic!() };
        assert_eq!(output["windows"], 1);
        let ToolOutcome::Done { output, .. } = call(&b, "workspace.list", json!({})).await else { panic!() };
        assert_eq!(output[0]["apps"], json!(["VS Code"]));

        // Appli déjà ouverte : rien n'est lancé, la fenêtre est seulement placée.
        let ToolOutcome::Done { output, .. } = call(&b, "workspace.restore", json!({"name": "dev"})).await else { panic!() };
        assert_eq!(output["placed"], 1);
        assert_eq!(*log.lock(), [r"arrange C:\m\Code.lnk 1 attente=false"]);

        // Appli fermée : lancée puis attendue avant la pose.
        log.lock().clear();
        let b = run(false);
        let ToolOutcome::Done { output, .. } = call(&b, "workspace.restore", json!({"name": "Dev"})).await else { panic!() };
        assert_eq!(output["launched"], 1);
        assert_eq!(*log.lock(), [r"open C:\m\Code.lnk", r"arrange C:\m\Code.lnk 1 attente=true"]);

        assert!(matches!(call(&b, "workspace.restore", json!({"name": "Inconnu"})).await, ToolOutcome::Failed { .. }));
        assert!(matches!(call(&b, "workspace.save", json!({"name": " "})).await, ToolOutcome::Failed { .. }));
        let ToolOutcome::NeedsConfirmation(p) = call(&b, "workspace.delete", json!({"name": "Dev"})).await else { panic!("confirmation attendue") };
        assert_eq!(p.text.summary, "Supprimer l'espace « Dev »");
        assert_eq!(super::list(&database.lock()).unwrap().len(), 1, "rien n'est supprimé avant confirmation");
        assert!(matches!(b.resolve(p.action_id, true).await, ToolOutcome::Done { .. }));
        assert!(super::list(&database.lock()).unwrap().is_empty());
    }
}
