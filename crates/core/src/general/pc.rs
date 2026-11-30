//! Outils `pc.*` : son, sortie audio, Wi-Fi, Bluetooth, batteries, Gestionnaire des tâches (libres) et alimentation (confirmation).
//! Le vrai contrôle (Core Audio, WinRT, Win32) vit dans src-tauri.
use crate::tools::helpers::{bad, failed, low, parse, spec, untrusted};
use crate::tools::{ConfirmationText, Permission, Risk, Tool, ToolError, ToolResult, ToolSpec};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Power {
    Lock,
    Sleep,
    Restart,
    Shutdown,
}

/// Volume maître du périphérique de sortie par défaut, en pourcentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Volume {
    pub percent: u8,
    pub muted: bool,
}

/// Son d'une application (toutes ses sessions audio, sur toutes les sorties). `key` : nom de l'exe en minuscules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppAudio {
    pub key: String,
    pub name: String,
    pub percent: u8,
    pub muted: bool,
    /// Joue du son en ce moment.
    pub active: bool,
}

/// Application visée par un nom libre (« discord ») : nom exact d'abord, sinon un seul nom qui le contient.
pub fn pick_app<'a>(apps: &'a [AppAudio], query: &str) -> Result<&'a AppAudio, String> {
    let q = crate::when::norm(query);
    let q = q.trim_end_matches(".exe");
    let names = |l: &[&AppAudio]| l.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
    if let Some(a) = apps.iter().find(|a| a.key == q || crate::when::norm(&a.name) == q) {
        return Ok(a);
    }
    let hits: Vec<&AppAudio> = apps.iter().filter(|a| !q.is_empty() && (a.key.contains(q) || crate::when::norm(&a.name).contains(q))).collect();
    match hits.as_slice() {
        [a] => Ok(a),
        [] => Err(format!("aucune application « {query} » n'a de son ouvert (en cours : {})", names(&apps.iter().collect::<Vec<_>>()))),
        _ => Err(format!("plusieurs applications correspondent : {}", names(&hits))),
    }
}

/// Sortie audio active (casque, enceintes…) ; `default` : celle que Windows utilise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AudioOutput {
    pub id: String,
    pub name: String,
    pub default: bool,
}

/// Sortie visée par un nom libre (« casque ») : nom exact d'abord, sinon un seul nom qui le contient.
pub fn pick_output<'a>(outs: &'a [AudioOutput], query: &str) -> Result<&'a AudioOutput, String> {
    let q = crate::when::norm(query);
    let names = |l: &[&AudioOutput]| l.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join(", ");
    if let Some(o) = outs.iter().find(|o| crate::when::norm(&o.name) == q) {
        return Ok(o);
    }
    let hits: Vec<&AudioOutput> = outs.iter().filter(|o| !q.is_empty() && crate::when::norm(&o.name).contains(&q)).collect();
    match hits.as_slice() {
        [o] => Ok(o),
        [] => Err(format!("aucune sortie audio « {query} » (disponibles : {})", names(&outs.iter().collect::<Vec<_>>()))),
        _ => Err(format!("plusieurs sorties correspondent : {}", names(&hits))),
    }
}

/// Batterie d'un périphérique connecté (lue localement : Bluetooth, manettes Xbox).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Battery {
    pub name: String,
    pub percent: u8,
    /// Manette : alerte sous 15 %.
    pub gamepad: bool,
    /// Niveau approché (XInput n'en donne que quatre).
    pub approx: bool,
}

/// Manette Bluetooth d'après son nom : Windows n'expose pas de catégorie simple.
pub fn looks_like_gamepad(name: &str) -> bool {
    // shortcut: reconnaissance par le nom, passer à la classe Bluetooth (COD) si des manettes y échappent.
    let n = name.to_lowercase();
    ["controller", "manette", "gamepad", "dualsense", "dualshock", "joy-con", "8bitdo"].iter().any(|k| n.contains(k))
}

/// Niveau XInput (vide, faible, moyen, plein) en pourcentage approché.
pub fn xinput_percent(level: u8) -> u8 { [5, 25, 60, 100][level.min(3) as usize] }

/// Bluetooth puis XInput, manettes d'abord ; une manette Xbox en Bluetooth n'apparaît qu'une fois (son % Bluetooth est plus fin).
pub fn merge_batteries(mut bt: Vec<Battery>, xinput: Vec<Battery>) -> Vec<Battery> {
    if !bt.iter().any(|b| b.gamepad && b.name.to_lowercase().contains("xbox")) {
        bt.extend(xinput);
    }
    bt.sort_by_key(|b| (!b.gamepad, b.name.to_lowercase()));
    bt
}

/// Manettes à signaler : sous 15 %, une seule fois par charge (réarmé à 30 % ou plus). `alerted` : noms déjà signalés.
pub fn low_gamepads(alerted: &mut std::collections::HashSet<String>, list: &[Battery]) -> Vec<Battery> {
    alerted.retain(|n| !list.iter().any(|b| &b.name == n && b.percent >= 30));
    list.iter().filter(|b| b.gamepad && b.percent < 15 && alerted.insert(b.name.clone())).cloned().collect()
}

pub trait PcControl: Send + Sync {
    fn volume(&self) -> Result<Volume, String>;
    fn set_volume(&self, percent: u8) -> Result<(), String>;
    fn set_mute(&self, muted: bool) -> Result<(), String>;
    /// `None` : aucun adaptateur Bluetooth.
    fn bluetooth(&self) -> Result<Option<bool>, String>;
    fn set_bluetooth(&self, on: bool) -> Result<(), String>;
    /// `None` : aucun adaptateur Wi-Fi.
    fn wifi(&self) -> Result<Option<bool>, String> { Err("Wi-Fi indisponible".into()) }
    fn set_wifi(&self, _on: bool) -> Result<(), String> { Err("Wi-Fi indisponible".into()) }
    /// Sorties audio actives.
    fn audio_outputs(&self) -> Result<Vec<AudioOutput>, String> { Err("sorties audio indisponibles".into()) }
    /// Sortie par défaut de Windows (tous les rôles).
    fn set_default_output(&self, _id: &str) -> Result<(), String> { Err("sorties audio indisponibles".into()) }
    fn task_manager(&self) -> Result<(), String>;
    fn power(&self, action: Power) -> Result<(), String>;
    /// Applications qui ont une session audio ouverte.
    fn apps(&self) -> Result<Vec<AppAudio>, String> { Err("mélangeur indisponible".into()) }
    fn set_app(&self, _key: &str, _percent: Option<u8>, _muted: Option<bool>) -> Result<(), String> { Err("mélangeur indisponible".into()) }
    /// Périphériques connectés dont la batterie est lisible.
    fn batteries(&self) -> Result<Vec<Battery>, String> { Err("batteries indisponibles".into()) }
}

type Pc = Arc<dyn PcControl>;

/// Les appels Windows peuvent attendre (WinRT, COM) : hors du worker async.
async fn blocking<T: Send + 'static>(pc: &Pc, f: impl FnOnce(&dyn PcControl) -> Result<T, String> + Send + 'static) -> Result<T, ToolError> {
    let pc = pc.clone();
    tokio::task::spawn_blocking(move || f(pc.as_ref())).await.map_err(failed)?.map_err(failed)
}

pub struct VolumeTool(pub Pc);
pub struct BluetoothTool(pub Pc);
pub struct WifiTool(pub Pc);
pub struct AudioOutputTool(pub Pc);
pub struct TaskManagerTool(pub Pc);
pub struct PowerTool(pub Pc);
pub struct AppVolumeTool(pub Pc);
pub struct BatteriesTool(pub Pc);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VolumeArgs {
    percent: Option<i64>,
    delta: Option<i64>,
    muted: Option<bool>,
}

#[async_trait]
impl Tool for VolumeTool {
    fn spec(&self) -> ToolSpec {
        spec("pc.volume", "Son du PC (sortie par défaut) : `percent` (0 à 100) ou `delta` (relatif), et/ou `muted` (couper ou rétablir). Sans argument : lit l'état.",
            json!({"type":"object","properties":{"percent":{"type":"integer","minimum":0,"maximum":100},"delta":{"type":"integer","minimum":-100,"maximum":100},"muted":{"type":"boolean"}}}), Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        let v: VolumeArgs = parse(a)?;
        match (v.percent, v.delta) {
            (Some(_), Some(_)) => Err(bad("donne `percent` ou `delta`, pas les deux")),
            (Some(p), _) if !(0..=100).contains(&p) => Err(bad("`percent` : 0 à 100")),
            (_, Some(d)) if !(-100..=100).contains(&d) => Err(bad("`delta` : -100 à 100")),
            _ => Ok(()),
        }
    }
    fn describe(&self, _: &Value) -> ConfirmationText { low("Régler le son du PC") }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let VolumeArgs { percent, delta, muted } = parse(a)?;
        let v = blocking(&self.0, move |pc| {
            let cur = pc.volume()?;
            let target = percent.or(delta.map(|d| cur.percent as i64 + d)).map(|p| p.clamp(0, 100) as u8);
            if let Some(p) = target {
                pc.set_volume(p)?;
            }
            // Régler un niveau rétablit le son, comme le curseur de Windows.
            if let Some(m) = muted.or(target.map(|_| false)) {
                pc.set_mute(m)?;
            }
            pc.volume()
        }).await?;
        Ok(ToolResult { output: json!(v), undo: None })
    }
}

#[derive(Deserialize)]
struct OnArgs {
    on: bool,
}

#[async_trait]
impl Tool for BluetoothTool {
    fn spec(&self) -> ToolSpec {
        spec("pc.bluetooth", "Active (`on`: true) ou désactive (`on`: false) le Bluetooth du PC.",
            json!({"type":"object","properties":{"on":{"type":"boolean"}},"required":["on"]}), Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> { parse::<OnArgs>(a).map(|_| ()) }
    fn describe(&self, _: &Value) -> ConfirmationText { low("Basculer le Bluetooth") }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let OnArgs { on } = parse(a)?;
        blocking(&self.0, move |pc| pc.set_bluetooth(on)).await?;
        Ok(ToolResult { output: json!({"on": on}), undo: None })
    }
}

#[async_trait]
impl Tool for WifiTool {
    fn spec(&self) -> ToolSpec {
        spec("pc.wifi", "Active (`on`: true) ou désactive (`on`: false) le Wi-Fi du PC.",
            json!({"type":"object","properties":{"on":{"type":"boolean"}},"required":["on"]}), Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> { parse::<OnArgs>(a).map(|_| ()) }
    fn describe(&self, _: &Value) -> ConfirmationText { low("Basculer le Wi-Fi") }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let OnArgs { on } = parse(a)?;
        blocking(&self.0, move |pc| pc.set_wifi(on)).await?;
        Ok(ToolResult { output: json!({"on": on}), undo: None })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputArgs {
    name: Option<String>,
}

#[async_trait]
impl Tool for AudioOutputTool {
    fn spec(&self) -> ToolSpec {
        // Noms des périphériques : choisis par leur fabricant, donc contenu non fiable.
        untrusted(spec("pc.audio_output", "Sortie audio du PC (casque, enceintes…) : avec `name` (« casque »), la choisit comme sortie par défaut ; sans argument, liste les sorties disponibles.",
            json!({"type":"object","properties":{"name":{"type":"string"}}}), Permission::Free))
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> { parse::<OutputArgs>(a).map(|_| ()) }
    fn describe(&self, _: &Value) -> ConfirmationText { low("Changer la sortie audio") }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let OutputArgs { name } = parse(a)?;
        let outs = blocking(&self.0, move |pc| {
            let mut outs = pc.audio_outputs()?;
            if let Some(q) = name {
                let id = pick_output(&outs, &q)?.id.clone();
                pc.set_default_output(&id)?;
                outs.iter_mut().for_each(|o| o.default = o.id == id);
            }
            Ok(outs)
        }).await?;
        Ok(ToolResult { output: json!({ "outputs": outs }), undo: None })
    }
}

#[async_trait]
impl Tool for TaskManagerTool {
    fn spec(&self) -> ToolSpec {
        spec("pc.task_manager", "Ouvre le Gestionnaire des tâches de Windows.", json!({"type":"object","properties":{}}), Permission::Free)
    }
    fn describe(&self, _: &Value) -> ConfirmationText { low("Ouvrir le Gestionnaire des tâches") }
    async fn run(&self, _: &Value) -> Result<ToolResult, ToolError> {
        blocking(&self.0, |pc| pc.task_manager()).await?;
        Ok(ToolResult { output: json!({"opened": true}), undo: None })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerArgs {
    action: Power,
}

fn power_args(a: &Value) -> Result<Power, ToolError> {
    match parse::<PowerArgs>(a)?.action {
        Power::Lock => Err(bad("action : sleep, restart ou shutdown")),
        p => Ok(p),
    }
}

#[async_trait]
impl Tool for PowerTool {
    fn spec(&self) -> ToolSpec {
        spec("pc.power", "Met le PC en veille (`sleep`), le redémarre (`restart`) ou l'éteint (`shutdown`) — confirmation requise.",
            json!({"type":"object","properties":{"action":{"type":"string","enum":["sleep","restart","shutdown"]}},"required":["action"]}), Permission::Confirm)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> { power_args(a).map(|_| ()) }
    fn describe(&self, a: &Value) -> ConfirmationText {
        let (summary, risk) = match power_args(a) {
            Ok(Power::Sleep) => ("Mettre le PC en veille", Risk::Medium),
            Ok(Power::Restart) => ("Redémarrer le PC", Risk::High),
            _ => ("Éteindre le PC", Risk::High),
        };
        ConfirmationText { summary: summary.into(), details: "Le travail non enregistré dans les applications ouvertes peut être perdu.".into(), risk }
    }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let p = power_args(a)?;
        blocking(&self.0, move |pc| pc.power(p)).await?;
        Ok(ToolResult { output: json!({"done": true}), undo: None })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppVolumeArgs {
    app: String,
    percent: Option<i64>,
    muted: Option<bool>,
}

#[async_trait]
impl Tool for AppVolumeTool {
    fn spec(&self) -> ToolSpec {
        spec("pc.app_volume", "Son d'une application (« baisse Discord à 30 % ») : `app` (nom), `percent` (0 à 100) et/ou `muted`. Régler un niveau rétablit son son.",
            json!({"type":"object","required":["app"],"properties":{"app":{"type":"string"},"percent":{"type":"integer","minimum":0,"maximum":100},"muted":{"type":"boolean"}}}), Permission::Free)
    }
    fn check(&self, a: &Value) -> Result<(), ToolError> {
        let v: AppVolumeArgs = parse(a)?;
        match v.percent {
            Some(p) if !(0..=100).contains(&p) => Err(bad("`percent` : 0 à 100")),
            None if v.muted.is_none() => Err(bad("donne `percent` et/ou `muted`")),
            _ => Ok(()),
        }
    }
    fn describe(&self, _: &Value) -> ConfirmationText { low("Régler le son d'une application") }
    async fn run(&self, a: &Value) -> Result<ToolResult, ToolError> {
        let AppVolumeArgs { app, percent, muted } = parse(a)?;
        let out = blocking(&self.0, move |pc| {
            let key = pick_app(&pc.apps()?, &app)?.key.clone();
            let percent = percent.map(|p| p.clamp(0, 100) as u8);
            pc.set_app(&key, percent, muted.or(percent.map(|_| false)))?;
            pc.apps()?.into_iter().find(|a| a.key == key).ok_or_else(|| "application disparue".to_string())
        }).await?;
        Ok(ToolResult { output: json!(out), undo: None })
    }
}

#[async_trait]
impl Tool for BatteriesTool {
    fn spec(&self) -> ToolSpec {
        // Noms des périphériques : choisis par leur fabricant ou leur propriétaire, donc contenu non fiable.
        untrusted(ToolSpec { sensitive_output: true, ..spec("pc.batteries", "Batterie des périphériques connectés (manettes, casques, souris, claviers Bluetooth, manettes Xbox) : nom et pourcentage (`approx` : niveau approché).",
            json!({"type":"object","properties":{}}), Permission::Free) })
    }
    fn describe(&self, _: &Value) -> ConfirmationText { low("Lire la batterie des périphériques") }
    async fn run(&self, _: &Value) -> Result<ToolResult, ToolError> {
        let list = blocking(&self.0, |pc| pc.batteries()).await?;
        Ok(ToolResult { output: json!({ "devices": list }), undo: None })
    }
}

pub fn all(pc: &Pc) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(VolumeTool(pc.clone())),
        Arc::new(BluetoothTool(pc.clone())),
        Arc::new(WifiTool(pc.clone())),
        Arc::new(AudioOutputTool(pc.clone())),
        Arc::new(TaskManagerTool(pc.clone())),
        Arc::new(PowerTool(pc.clone())),
        Arc::new(AppVolumeTool(pc.clone())),
        Arc::new(BatteriesTool(pc.clone())),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::db;
    use crate::tools::{Origin, Provenance, ToolBroker, ToolCall, ToolOutcome};
    use parking_lot::Mutex;

    /// Faux PC : rien ne touche la vraie machine.
    struct Fake {
        vol: Mutex<Volume>,
        bt: Mutex<bool>,
        log: Mutex<Vec<String>>,
        apps: Mutex<Vec<AppAudio>>,
        wifi: Mutex<bool>,
        outs: Mutex<Vec<AudioOutput>>,
    }
    impl PcControl for Fake {
        fn volume(&self) -> Result<Volume, String> { Ok(*self.vol.lock()) }
        fn set_volume(&self, p: u8) -> Result<(), String> { self.vol.lock().percent = p; Ok(()) }
        fn set_mute(&self, m: bool) -> Result<(), String> { self.vol.lock().muted = m; Ok(()) }
        fn bluetooth(&self) -> Result<Option<bool>, String> { Ok(Some(*self.bt.lock())) }
        fn set_bluetooth(&self, on: bool) -> Result<(), String> { *self.bt.lock() = on; Ok(()) }
        fn wifi(&self) -> Result<Option<bool>, String> { Ok(Some(*self.wifi.lock())) }
        fn set_wifi(&self, on: bool) -> Result<(), String> { *self.wifi.lock() = on; Ok(()) }
        fn audio_outputs(&self) -> Result<Vec<AudioOutput>, String> { Ok(self.outs.lock().clone()) }
        fn set_default_output(&self, id: &str) -> Result<(), String> {
            self.outs.lock().iter_mut().for_each(|o| o.default = o.id == id);
            Ok(())
        }
        fn task_manager(&self) -> Result<(), String> { self.log.lock().push("taskmgr".into()); Ok(()) }
        fn power(&self, a: Power) -> Result<(), String> { self.log.lock().push(format!("{a:?}")); Ok(()) }
        fn apps(&self) -> Result<Vec<AppAudio>, String> { Ok(self.apps.lock().clone()) }
        fn batteries(&self) -> Result<Vec<Battery>, String> { Ok(vec![bat("Manette Xbox 1", 5, true)]) }
        fn set_app(&self, key: &str, p: Option<u8>, m: Option<bool>) -> Result<(), String> {
            let mut l = self.apps.lock();
            let a = l.iter_mut().find(|a| a.key == key).ok_or("inconnue")?;
            a.percent = p.unwrap_or(a.percent);
            a.muted = m.unwrap_or(a.muted);
            Ok(())
        }
    }

    fn bat(name: &str, percent: u8, gamepad: bool) -> Battery { Battery { name: name.into(), percent, gamepad, approx: false } }

    #[tokio::test]
    async fn batteries_lues_et_alerte_une_fois_par_charge() {
        let (_, b) = setup();
        let ToolOutcome::Done { output, .. } = b.call(call("pc.batteries", json!({}))).await else { panic!() };
        assert_eq!(output["devices"][0]["name"], "Manette Xbox 1");
        assert!(looks_like_gamepad("Xbox Wireless Controller") && looks_like_gamepad("DualSense Wireless Controller") && !looks_like_gamepad("LIFT"));
        assert_eq!((xinput_percent(0), xinput_percent(3), xinput_percent(9)), (5, 100, 100));
        let xb = |p| Battery { approx: true, ..bat("Manette Xbox 1", p, true) };
        let m = merge_batteries(vec![bat("LIFT", 65, false)], vec![xb(60)]);
        assert_eq!(m.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Manette Xbox 1", "LIFT"]);
        assert_eq!(merge_batteries(vec![bat("Xbox Wireless Controller", 40, true)], vec![xb(60)]).len(), 1, "pas de doublon Bluetooth/XInput");
        let mut seen = std::collections::HashSet::new();
        let mouse = bat("LIFT", 3, false);
        assert_eq!(low_gamepads(&mut seen, &[xb(5), mouse.clone()]), [xb(5)], "les souris ne déclenchent rien");
        assert!(low_gamepads(&mut seen, &[xb(5)]).is_empty(), "une seule fois");
        assert!(low_gamepads(&mut seen, &[]).is_empty() && low_gamepads(&mut seen, &[xb(5)]).is_empty(), "débranchée puis rebranchée sans charge : rien");
        assert!(low_gamepads(&mut seen, &[xb(25)]).is_empty());
        assert!(low_gamepads(&mut seen, &[xb(5)]).is_empty(), "25 % ne réarme pas (XInput oscille)");
        low_gamepads(&mut seen, &[xb(60)]);
        assert_eq!(low_gamepads(&mut seen, &[xb(5)]).len(), 1, "rechargée puis vide : nouvelle alerte");
    }

    fn out(id: &str, name: &str, default: bool) -> AudioOutput { AudioOutput { id: id.into(), name: name.into(), default } }

    #[tokio::test]
    async fn wifi_et_sortie_audio() {
        let (fake, b) = setup();
        assert!(matches!(b.call(call("pc.wifi", json!({"on": false}))).await, ToolOutcome::Done { .. }));
        assert!(!*fake.wifi.lock());
        let ToolOutcome::Done { output, .. } = b.call(call("pc.audio_output", json!({}))).await else { panic!() };
        assert_eq!(output["outputs"].as_array().unwrap().len(), 3);
        assert!(matches!(b.call(call("pc.audio_output", json!({"name": "arctis"}))).await, ToolOutcome::Done { .. }));
        assert_eq!(fake.outs.lock().iter().find(|o| o.default).unwrap().id, "b");
        for bad in [json!({"name": "casque"}), json!({"name": "hdmi"}), json!({"nom": "x"})] {
            assert!(matches!(b.call(call("pc.audio_output", bad.clone())).await, ToolOutcome::Failed { .. }), "{bad}");
        }
    }

    fn app(key: &str, name: &str) -> AppAudio { AppAudio { key: key.into(), name: name.into(), percent: 100, muted: false, active: true } }

    fn setup() -> (Arc<Fake>, ToolBroker) {
        let fake = Arc::new(Fake { vol: Mutex::new(Volume { percent: 50, muted: true }), bt: Mutex::new(false), log: Mutex::default(), wifi: Mutex::new(true),
            outs: Mutex::new(vec![out("a", "Haut-parleurs (Realtek)", true), out("b", "Casque (Arctis Nova Pro)", false), out("c", "Casque (Bluetooth)", false)]),
            apps: Mutex::new(vec![app("discord", "Discord"), app("chrome", "Chrome"), app("msedge", "Msedge"), app("system", "Sons système")]) });
        let pc: Pc = fake.clone();
        (fake, ToolBroker::new(Arc::new(Mutex::new(db())), Arc::new(|| 1_000), all(&pc)).unwrap())
    }

    fn call(tool: &str, args: Value) -> ToolCall {
        ToolCall { tool: tool.into(), args, provenance: Provenance::User, origin: Origin::User }
    }

    #[tokio::test]
    async fn volume_muet_et_bluetooth_sans_carte() {
        let (fake, b) = setup();
        let ToolOutcome::Done { output, .. } = b.call(call("pc.volume", json!({"percent": 30}))).await else { panic!() };
        assert_eq!(output, json!({"percent": 30, "muted": false}));
        b.call(call("pc.volume", json!({"delta": 90}))).await;
        assert_eq!(fake.vol.lock().percent, 100);
        b.call(call("pc.volume", json!({"muted": true}))).await;
        assert_eq!(*fake.vol.lock(), Volume { percent: 100, muted: true });
        for bad in [json!({"percent": 101}), json!({"percent": 5, "delta": 1}), json!({"volume": 3})] {
            assert!(matches!(b.call(call("pc.volume", bad.clone())).await, ToolOutcome::Failed { .. }), "{bad}");
        }
        assert!(matches!(b.call(call("pc.bluetooth", json!({"on": true}))).await, ToolOutcome::Done { .. }));
        assert!(*fake.bt.lock());
        assert!(matches!(b.call(call("pc.task_manager", json!({}))).await, ToolOutcome::Done { .. }));
        assert_eq!(*fake.log.lock(), ["taskmgr"]);
    }

    #[tokio::test]
    async fn volume_par_application() {
        let (fake, b) = setup();
        let ToolOutcome::Done { output, .. } = b.call(call("pc.app_volume", json!({"app": "discord", "percent": 30}))).await else { panic!() };
        assert_eq!((output["key"].as_str(), output["percent"].as_u64()), (Some("discord"), Some(30)));
        b.call(call("pc.app_volume", json!({"app": "Chrome.exe", "muted": true}))).await;
        assert!(fake.apps.lock()[1].muted);
        for bad in [json!({"app": "discord"}), json!({"app": "discord", "percent": 101}), json!({"app": "spotify", "percent": 5}), json!({"app": "c", "percent": 5})] {
            assert!(matches!(b.call(call("pc.app_volume", bad.clone())).await, ToolOutcome::Failed { .. }), "{bad}");
        }
        let l = fake.apps.lock().clone();
        assert_eq!(pick_app(&l, "sons").unwrap().key, "system");
        assert!(pick_app(&l, "e").unwrap_err().contains("plusieurs"));
        assert!(pick_app(&l, "spotify").unwrap_err().contains("Discord, Chrome"));
    }

    #[tokio::test]
    async fn alimentation_sur_carte_seulement() {
        let (fake, b) = setup();
        let ToolOutcome::NeedsConfirmation(p) = b.call(call("pc.power", json!({"action": "shutdown"}))).await else { panic!() };
        assert_eq!(p.text.summary, "Éteindre le PC");
        assert!(fake.log.lock().is_empty(), "rien avant l'approbation");
        assert!(matches!(b.resolve(p.action_id, false).await, ToolOutcome::Rejected { .. }));
        assert!(fake.log.lock().is_empty());
        let ToolOutcome::NeedsConfirmation(p) = b.call(call("pc.power", json!({"action": "restart"}))).await else { panic!() };
        assert!(matches!(b.resolve(p.action_id, true).await, ToolOutcome::Done { .. }));
        assert_eq!(*fake.log.lock(), ["Restart"]);
        assert!(matches!(b.call(call("pc.power", json!({"action": "lock"}))).await, ToolOutcome::Failed { .. }));
    }
}
