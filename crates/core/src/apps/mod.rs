//! Inventaire des applications du menu Démarrer : raccourcis `.lnk`, puis applications du Store et de Windows
//! (`Get-StartApps`, comme la recherche de Windows), lancées par `shell:AppsFolder\<AppID>`.
pub mod tools;

use crate::search::{Item, ItemKind};
use parking_lot::RwLock;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

pub const MAX_AGE_MS: i64 = 6 * 3600 * 1000;
const EXCLUDED: [&str; 6] = ["uninstall", "désinstaller", "désinstallation", "help", "aide", "readme"];
const MAX_DEPTH: usize = 8;

fn excluded(title: &str) -> bool {
    let t = title.to_lowercase();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    words.iter().any(|w| EXCLUDED.contains(w)) || words.windows(2).any(|w| w == ["read", "me"])
}

/// Raccourcis lancés par Windows : `.lnk` et `.url` (jeux Steam et Epic).
fn is_shortcut(p: &Path) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk") || x.eq_ignore_ascii_case("url"))
}

fn walk(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let p = e.path();
        if ft.is_dir() {
            if depth < max_depth {
                walk(&p, depth + 1, max_depth, out);
            }
        } else if ft.is_file() && is_shortcut(&p) {
            out.push(p);
        }
    }
}

/// Raccourcis de `dirs` : récursif pour le menu Démarrer, à plat (`recursive` faux) pour le Bureau.
/// En cas de doublon de titre, le premier dossier gagne ; sans outils de désinstallation/aide ; triés par titre.
pub fn scan(dirs: &[(PathBuf, bool)]) -> Vec<Item> {
    let mut files = vec![];
    for (d, recursive) in dirs {
        let mut f = vec![];
        walk(d, 0, if *recursive { MAX_DEPTH } else { 0 }, &mut f);
        f.sort();
        files.extend(f);
    }
    let mut seen = HashSet::new();
    let mut items: Vec<Item> = files
        .into_iter()
        .filter_map(|p| {
            // « Rocket League®.url » : les marques déposées gênent la recherche et l'affichage.
            let title = p.file_stem()?.to_string_lossy().replace(['®', '™', '©'], "").trim().to_string();
            (!excluded(&title) && seen.insert(title.to_lowercase()))
                .then(|| Item { kind: ItemKind::App, key: p.to_string_lossy().into_owned(), title, subtitle: "Application".into() })
        })
        .collect();
    items.sort_by_key(|i| i.title.to_lowercase());
    items
}

/// Préfixe des clés d'applications lancées par leur AppID.
pub const APPS_FOLDER: &str = r"shell:AppsFolder\";

/// Ajoute à `items` les applications de `Get-StartApps | ConvertTo-Json` absentes des raccourcis (même titre) ; triées par titre.
pub fn merge_start_apps(mut items: Vec<Item>, json: &str) -> Vec<Item> {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum OneOrMany { Many(Vec<StartApp>), One(StartApp) }
    #[derive(serde::Deserialize)]
    struct StartApp {
        #[serde(rename = "Name")]
        name: String,
        #[serde(rename = "AppID")]
        app_id: String,
    }
    let apps = match serde_json::from_str::<OneOrMany>(json.trim_start_matches('\u{feff}')) {
        Ok(OneOrMany::Many(v)) => v,
        Ok(OneOrMany::One(a)) => vec![a],
        Err(_) => return items,
    };
    let mut seen: HashSet<String> = items.iter().map(|i| i.title.to_lowercase()).collect();
    for a in apps {
        let (title, id) = (a.name.trim().to_string(), a.app_id.trim());
        // L'AppID (parfois steam://…) passe en argument séparé à explorer.exe via shell:AppsFolder : ni guillemet ni contrôle.
        let id_ok = !id.is_empty() && id.len() <= 512 && !id.contains('"') && !id.chars().any(char::is_control);
        if title.is_empty() || !id_ok || excluded(&title) || !seen.insert(title.to_lowercase()) {
            continue;
        }
        items.push(Item { kind: ItemKind::App, key: format!("{APPS_FOLDER}{id}"), title, subtitle: "Application".into() });
    }
    items.sort_by_key(|i| i.title.to_lowercase());
    items
}

pub type OnLaunch = Box<dyn Fn(&str) + Send + Sync>;

/// Inventaire partagé et date du dernier balayage (0 = jamais).
#[derive(Default)]
pub struct Inventory {
    /// Partagé par `Arc` : la recherche le reprend à chaque frappe sans copier les items.
    pub items: RwLock<Arc<Vec<Item>>>,
    scanned_ms: AtomicI64,
    /// Appelé avec la clé après chaque lancement par `apps.launch` (IRIS comme la barre) : compte l'usage.
    pub on_launch: std::sync::OnceLock<OnLaunch>,
}

impl Inventory {
    pub fn set(&self, items: Vec<Item>, now_ms: i64) {
        *self.items.write() = Arc::new(items);
        self.scanned_ms.store(now_ms, Ordering::SeqCst);
    }
    pub fn stale(&self, now_ms: i64) -> bool {
        now_ms - self.scanned_ms.load(Ordering::SeqCst) > MAX_AGE_MS
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.items.read().iter().any(|i| i.key == key)
    }

    /// Clé de l'application désignée par `q` : sa clé exacte, son nom (casse et ponctuation ignorées), sinon le
    /// même nom à l'oreille, le nom le plus court qui le contient (« rocket » -> « Rocket League »), un sigle, puis
    /// un nom proche sans ambiguïté (transcription de la voix). IRIS ne connaît que les noms.
    pub fn resolve(&self, q: &str) -> Option<(String, String)> {
        let items = self.items.read();
        if let Some(i) = items.iter().find(|i| i.key == q) {
            return Some((i.key.clone(), i.title.clone()));
        }
        let norm = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        let q = norm(q);
        if q.is_empty() {
            return None;
        }
        let pick = |i: &Item| (i.key.clone(), i.title.clone());
        // Même nom à l'oreille (« ONIX » → Onyx) avant le nom qui contient la requête (« SONIX »).
        let ph = phonetic(&q);
        let heard: Vec<&Item> = items.iter().filter(|i| phonetic(&i.title) == ph).collect();
        if let Some(found) = items.iter().find(|i| norm(&i.title) == q).map(pick)
            .or_else(|| if let [one] = heard[..] { Some(pick(one)) } else { None })
            .or_else(|| items.iter().filter(|i| norm(&i.title).contains(&q)).min_by_key(|i| i.title.len()).map(pick)) {
            return Some(found);
        }
        // Sigles (« VS Code », « vscode » → Visual Studio Code), puis nom mal transcrit par la voix : seulement sans ambiguïté.
        let letters: String = q.chars().filter(|c| c.is_alphanumeric()).collect();
        let acro: Vec<&Item> = items.iter().filter(|i| acronym(&letters, &norm(&i.title).split(' ').collect::<Vec<_>>())).collect();
        if let [one] = acro[..] {
            return Some(pick(one));
        }
        if ph.len() < 3 {
            return None;
        }
        let max = if ph.len() <= 5 { 1 } else { 2 };
        let mut scored: Vec<((usize, bool), &Item)> = items.iter().map(|i| (fuzzy(&ph, &i.title), i)).filter(|(s, _)| s.0 <= max).collect();
        scored.sort_by_key(|(s, _)| *s);
        match scored[..] {
            [(_, one)] => Some(pick(one)),
            [(a, one), (b, _), ..] if a < b => Some(pick(one)),
            _ => None,
        }
    }

    /// Message pour IRIS quand `resolve` échoue : les trois noms les plus proches, pour demander confirmation.
    pub fn not_found(&self, q: &str) -> String {
        let ph = phonetic(q);
        let items = self.items.read();
        let mut near: Vec<((usize, bool), &str)> = items.iter().map(|i| (fuzzy(&ph, &i.title), i.title.as_str())).collect();
        near.sort_by_key(|(s, t)| (*s, t.len()));
        let names: Vec<&str> = near.iter().take(3).map(|(_, t)| *t).collect();
        if names.is_empty() {
            return format!("Je ne trouve pas « {q} » parmi les applications de ce PC.");
        }
        format!("Je ne trouve pas « {q} » parmi les applications de ce PC. Tu voulais dire : {} ?", names.join(", "))
    }
}

/// `q` (lettres collées) = suite, dans l'ordre, de mots entiers ou d'initiales de tous les mots du titre (au moins deux).
fn acronym(q: &str, words: &[&str]) -> bool {
    fn go(q: &str, w: &[&str]) -> bool {
        let Some((first, rest)) = w.split_first() else { return q.is_empty() };
        (q.starts_with(first) && go(&q[first.len()..], rest)) || first.chars().next().is_some_and(|c| q.starts_with(c) && go(&q[c.len_utf8()..], rest))
    }
    words.len() >= 2 && q.len() >= 2 && go(q, words)
}

/// Graphie simplifiée pour comparer des noms entendus : accents, y/i, ph/f, qu/c/k, x/ks, lettres doublées.
fn phonetic(s: &str) -> String {
    let base: String = s.to_lowercase().chars().filter_map(|c| match c {
        'à' | 'â' | 'ä' => Some('a'),
        'é' | 'è' | 'ê' | 'ë' => Some('e'),
        'î' | 'ï' | 'y' => Some('i'),
        'ô' | 'ö' => Some('o'),
        'ù' | 'û' | 'ü' => Some('u'),
        'ç' => Some('s'),
        c if c.is_alphanumeric() => Some(c),
        _ => None,
    }).collect();
    let base = base.replace("ph", "f").replace("qu", "k").replace("ck", "k").replace('c', "k").replace('x', "ks");
    let mut out = String::new();
    for c in base.chars() {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != *cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Distance de `ph` (déjà phonétique) au titre entier, sinon à l'un de ses mots (le titre entier l'emporte à égalité).
fn fuzzy(ph: &str, title: &str) -> (usize, bool) {
    let whole = levenshtein(ph, &phonetic(title));
    let word = title.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| levenshtein(ph, &phonetic(w))).min().unwrap_or(usize::MAX);
    if whole <= word { (whole, false) } else { (word, true) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_deduplique_et_exclut() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b").join("Outils"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        for (d, n) in [
            (&a, "Firefox.lnk"),
            (&b, "firefox.LNK"),
            (&a, "Code.lnk"),
            (&b, "Uninstall Foo.lnk"),
            (&a, "Désinstaller Bar.lnk"),
            (&a, "Help.lnk"),
            (&b, "Read me.lnk"),
            (&a, "Aide Baz.lnk"),
            (&a, "notes.txt"),
            (&a, "Tomb Raider.lnk"),
            (&b, "Helpdesk.lnk"),
            (&b, "Aide de Foo.lnk"),
        ] {
            std::fs::write(d.join(n), "").unwrap();
        }
        let titles: Vec<_> = scan(&[(a, true), (b, true)]).into_iter().map(|i| i.title).collect();
        assert_eq!(titles, ["Code", "Firefox", "Helpdesk", "Tomb Raider"]);
    }

    #[test]
    fn le_premier_dossier_gagne_les_doublons() {
        let t = tempfile::tempdir().unwrap();
        let (user, common) = (t.path().join("user"), t.path().join("common"));
        std::fs::create_dir_all(&user).unwrap();
        std::fs::create_dir_all(&common).unwrap();
        std::fs::write(user.join("App.lnk"), "").unwrap();
        std::fs::write(common.join("App.lnk"), "").unwrap();
        let items = scan(&[(user.clone(), true), (common, true)]);
        assert_eq!(items.len(), 1);
        assert!(items[0].key.starts_with(&*user.to_string_lossy()));
    }

    #[test]
    fn applications_du_store_ajoutees_sans_doublon() {
        let lnk = vec![Item { kind: ItemKind::App, key: r"C:\m\Firefox.lnk".into(), title: "Firefox".into(), subtitle: "Application".into() }];
        let json = r#"[{"Name":"Calculatrice","AppID":"Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"},
            {"Name":"firefox","AppID":"308046B0AF4A39CB"},{"Name":"Désinstaller X","AppID":"a!b"},
            {"Name":"Piège","AppID":"x\" & calc"},{"Name":"","AppID":"vide"}]"#;
        let items = merge_start_apps(lnk.clone(), json);
        let t: Vec<_> = items.iter().map(|i| (i.title.as_str(), i.key.as_str())).collect();
        assert_eq!(t, [("Calculatrice", r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), ("Firefox", r"C:\m\Firefox.lnk")]);
        let one = merge_start_apps(vec![], r#"{"Name":"Photos","AppID":"Microsoft.Windows.Photos_8wekyb3d8bbwe!App"}"#);
        assert_eq!(one.len(), 1);
        assert_eq!(merge_start_apps(lnk.clone(), "pas du json"), lnk);
    }

    #[test]
    fn bureau_a_plat_avec_raccourcis_url() {
        let t = tempfile::tempdir().unwrap();
        let desk = t.path().join("Bureau");
        std::fs::create_dir_all(desk.join("dossier")).unwrap();
        for n in ["Rocket League®.url", "GTA V.lnk", "notes.txt", "dossier/Caché.lnk"] {
            std::fs::write(desk.join(n), "").unwrap();
        }
        let titles: Vec<_> = scan(&[(desk, false)]).into_iter().map(|i| i.title).collect();
        assert_eq!(titles, ["GTA V", "Rocket League"]);
    }

    #[test]
    fn resolution_par_nom() {
        let inv = Inventory::default();
        let it = |k: &str, t: &str| Item { kind: ItemKind::App, key: k.into(), title: t.into(), subtitle: String::new() };
        inv.set(vec![it("k1", "Rocket League"), it("k2", "Rocket League Tracker"), it("k3", "Discord"), it("k4", "Discord Canary")], 1);
        let key = |q: &str| inv.resolve(q).map(|(k, _)| k);
        assert_eq!(key("k3").as_deref(), Some("k3"));
        assert_eq!(key("rocket league").as_deref(), Some("k1"));
        assert_eq!(key("ROCKET").as_deref(), Some("k1"), "le plus court gagne");
        assert_eq!(key("discord").as_deref(), Some("k3"));
        assert_eq!(key("tracker").as_deref(), Some("k2"));
        assert!(key("steam").is_none() && key(" ").is_none());
    }

    #[test]
    fn resolution_par_sigle_et_a_l_oreille() {
        let inv = Inventory::default();
        let it = |t: &str| Item { kind: ItemKind::App, key: format!("k:{t}"), title: t.into(), subtitle: String::new() };
        inv.set(["Visual Studio Code", "Onyx", "SONIX", "Discord", "Discord Canary", "Word", "WordPad", "Paint", "Point", "Spotify"].map(it).to_vec(), 1);
        let title = |q: &str| inv.resolve(q).map(|(_, t)| t);
        assert_eq!(title("VS Code").as_deref(), Some("Visual Studio Code"));
        assert_eq!(title("vscode").as_deref(), Some("Visual Studio Code"));
        assert_eq!(title("ONIX").as_deref(), Some("Onyx"), "Whisper transcrit « ONIX » ; pas SONIX qui le contient");
        assert_eq!(title("sonix").as_deref(), Some("SONIX"));
        assert_eq!(title("discorde").as_deref(), Some("Discord"), "jamais Discord Canary");
        assert_eq!(title("discord canari").as_deref(), Some("Discord Canary"));
        assert_eq!(title("word").as_deref(), Some("Word"));
        assert_eq!(title("wort").as_deref(), Some("Word"));
        assert_eq!(title("wordpad").as_deref(), Some("WordPad"));
        assert_eq!(title("spotifaille"), None, "trop loin");
        assert_eq!(title("pint"), None, "Paint ou Point : ambigu, on ne devine pas");
        let msg = inv.not_found("Onixe Studio");
        assert!(msg.starts_with("Je ne trouve pas « Onixe Studio »") && msg.contains("Tu voulais dire : "), "{msg}");
        assert_eq!(Inventory::default().not_found("x"), "Je ne trouve pas « x » parmi les applications de ce PC.");
        let near = inv.not_found("Pint");
        assert!(near.contains("Paint") && near.contains("Point"), "{near}");
    }

    #[test]
    fn inventaire_perime_apres_6h() {
        let inv = Inventory::default();
        assert!(inv.stale(MAX_AGE_MS + 1));
        inv.set(vec![], 1_000);
        assert!(!inv.stale(1_000 + MAX_AGE_MS));
        assert!(inv.stale(1_001 + MAX_AGE_MS));
    }
}
