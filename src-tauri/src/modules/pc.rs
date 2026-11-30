//! Contrôles rapides du PC (son, Wi-Fi, Bluetooth, alimentation) : appels Windows réels, jamais lancés par les tests (R8).
use super::audio;
use oniris_core::general::pc::{self as core_pc, AppAudio, AudioOutput, Battery, PcControl, Power, Volume};
use parking_lot::Mutex;
use serde::Serialize;
use std::path::Path;
use windows::Devices::Radios::RadioKind;

pub struct Win32Pc;

fn system32(exe: &str) -> std::path::PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    Path::new(&root).join("System32").join(exe)
}

/// Radio Windows (Bluetooth, Wi-Fi) ; `None` : pas d'adaptateur de ce type.
fn radio(kind: RadioKind, label: &str) -> Result<Option<windows::Devices::Radios::Radio>, String> {
    use windows::Devices::Radios::Radio;
    let radios = Radio::GetRadiosAsync().and_then(|op| op.join()).map_err(|e| format!("{label} : {}", e.message()))?;
    Ok(radios.into_iter().find(|r| r.Kind().is_ok_and(|k| k == kind)))
}

fn radio_on(kind: RadioKind, label: &str) -> Result<Option<bool>, String> {
    use windows::Devices::Radios::RadioState;
    Ok(radio(kind, label)?.map(|r| r.State().is_ok_and(|s| s == RadioState::On)))
}

fn set_radio(kind: RadioKind, label: &str, on: bool) -> Result<(), String> {
    use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioState};
    let allowed = |s: windows::core::Result<RadioAccessStatus>| match s {
        Ok(RadioAccessStatus::Allowed) => Ok(()),
        _ => Err(format!("Windows refuse l'accès au {label} (Paramètres > Confidentialité > Radios).")),
    };
    allowed(Radio::RequestAccessAsync().and_then(|op| op.join()))?;
    let r = radio(kind, label)?.ok_or_else(|| format!("Aucun adaptateur {label} sur ce PC."))?;
    allowed(r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|op| op.join()))
}

/// DEVPKEY_Bluetooth_Battery : pourcentage que Windows lit lui-même (profil mains libres, service Batterie BLE).
const BT_BATTERY: windows::Win32::Foundation::DEVPROPKEY =
    windows::Win32::Foundation::DEVPROPKEY { fmtid: windows::core::GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };

/// Nœuds présents qui portent une batterie Bluetooth : (identifiant d'instance en majuscules, %).
fn battery_nodes() -> windows::core::Result<Vec<(String, u8)>> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows::Win32::Devices::Properties::DEVPROPTYPE;
    // SAFETY: liste détruite avant de sortir ; tampons locaux valides pendant chaque appel.
    unsafe {
        let set = SetupDiGetClassDevsW(None, windows::core::PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_ALLCLASSES)?;
        let mut out = vec![];
        for i in 0.. {
            let mut d = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut d).is_err() {
                break;
            }
            let (mut ty, mut v, mut id) = (DEVPROPTYPE::default(), [0u8; 1], [0u16; 512]);
            if SetupDiGetDevicePropertyW(set, &d, &BT_BATTERY, &mut ty, Some(&mut v), None, 0).is_ok()
                && SetupDiGetDeviceInstanceIdW(set, &d, Some(&mut id), None).is_ok()
            {
                let n = id.iter().position(|&c| c == 0).unwrap_or(id.len());
                out.push((String::from_utf16_lossy(&id[..n]).to_uppercase(), v[0].min(100)));
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
        Ok(out)
    }
}

/// Appareils Bluetooth connectés (classiques et BLE, nom affiché par Windows) dont un nœud porte une batterie.
/// Le nœud est retrouvé par l'adresse de l'appareil, présente dans son identifiant d'instance.
fn bluetooth_batteries() -> windows::core::Result<Vec<Battery>> {
    use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
    use windows::Devices::Enumeration::DeviceInformation;
    let nodes = battery_nodes()?;
    if nodes.is_empty() {
        return Ok(vec![]);
    }
    let mut out: Vec<Battery> = vec![];
    for sel in [
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)?,
        BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)?,
    ] {
        for d in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
            let (Ok(id), Ok(name)) = (d.Id(), d.Name()) else { continue };
            // « BluetoothLE#BluetoothLE<local>-db:ca:67:2f:85:c8 » → « DBCA672F85C8 »
            let addr: String = id.to_string().rsplit('-').next().unwrap_or_default().replace(':', "").to_uppercase();
            let name = name.to_string();
            let hit = (addr.len() == 12).then(|| nodes.iter().find(|(n, _)| n.contains(&addr))).flatten();
            if let Some((_, percent)) = hit {
                if !out.iter().any(|b| b.name == name) {
                    out.push(Battery { gamepad: core_pc::looks_like_gamepad(&name), name, percent: *percent, approx: false });
                }
            }
        }
    }
    Ok(out)
}

/// Manettes Xbox (XInput 1.4) sur batterie ; filaires et absentes ignorées.
fn xinput_batteries() -> Vec<Battery> {
    use windows::Win32::UI::Input::XboxController::{XInputGetBatteryInformation, BATTERY_DEVTYPE_GAMEPAD, BATTERY_TYPE_DISCONNECTED, BATTERY_TYPE_WIRED, XINPUT_BATTERY_INFORMATION};
    (0..4u32).filter_map(|i| {
        let mut b = XINPUT_BATTERY_INFORMATION::default();
        // SAFETY: structure locale, valide pendant l'appel.
        let err = unsafe { XInputGetBatteryInformation(i, BATTERY_DEVTYPE_GAMEPAD, &mut b) };
        (err == 0 && b.BatteryType != BATTERY_TYPE_WIRED && b.BatteryType != BATTERY_TYPE_DISCONNECTED)
            .then(|| Battery { name: format!("Manette Xbox {}", i + 1), percent: core_pc::xinput_percent(b.BatteryLevel.0), gamepad: true, approx: true })
    }).collect()
}

impl PcControl for Win32Pc {
    fn volume(&self) -> Result<Volume, String> { audio::volume() }
    fn set_volume(&self, percent: u8) -> Result<(), String> { audio::set_volume(percent) }
    fn set_mute(&self, muted: bool) -> Result<(), String> { audio::set_mute(muted) }
    fn apps(&self) -> Result<Vec<AppAudio>, String> { Ok(audio::apps()?.into_iter().map(|(a, _)| a).collect()) }
    fn set_app(&self, key: &str, percent: Option<u8>, muted: Option<bool>) -> Result<(), String> { audio::set_app(key, percent, muted) }
    fn batteries(&self) -> Result<Vec<Battery>, String> {
        let bt = bluetooth_batteries().map_err(|e| format!("batteries : {}", e.message()))?;
        Ok(core_pc::merge_batteries(bt, xinput_batteries()))
    }
    fn bluetooth(&self) -> Result<Option<bool>, String> { radio_on(RadioKind::Bluetooth, "Bluetooth") }
    fn set_bluetooth(&self, on: bool) -> Result<(), String> { set_radio(RadioKind::Bluetooth, "Bluetooth", on) }
    fn wifi(&self) -> Result<Option<bool>, String> { radio_on(RadioKind::WiFi, "Wi-Fi") }
    fn set_wifi(&self, on: bool) -> Result<(), String> { set_radio(RadioKind::WiFi, "Wi-Fi", on) }
    fn audio_outputs(&self) -> Result<Vec<AudioOutput>, String> {
        Ok(audio::outputs()?.into_iter().map(|o| AudioOutput { id: o.id, name: o.name, default: o.default }).collect())
    }
    fn set_default_output(&self, id: &str) -> Result<(), String> { audio::set_default_output(id) }
    fn task_manager(&self) -> Result<(), String> {
        // ShellExecute : Windows gère lui-même l'élévation que demande taskmgr.
        crate::launch::open_path(&system32("Taskmgr.exe"));
        Ok(())
    }
    fn power(&self, action: Power) -> Result<(), String> {
        let shutdown = |flag: &str| {
            crate::launch::spawn_hidden(&system32("shutdown.exe").to_string_lossy(), &[flag.into(), "/t".into(), "0".into()], None, &[])
                .map(drop)
                .map_err(|e| format!("arrêt impossible : {e}"))
        };
        match action {
            // SAFETY: appels Win32 sans argument pointeur.
            Power::Lock => unsafe { windows::Win32::System::Shutdown::LockWorkStation() }.map_err(|e| e.message()),
            Power::Sleep => {
                // Veille (pas veille prolongée), réveils programmés permis.
                let ok = unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false) };
                if ok { Ok(()) } else { Err("Windows a refusé la mise en veille".into()) }
            }
            Power::Restart => shutdown("/r"),
            Power::Shutdown => shutdown("/s"),
        }
    }
}

/// Son de la sortie par défaut ; `volume` absent : `volume_error` dit pourquoi (affiché au survol).
#[derive(Serialize)]
pub struct Sound {
    volume: Option<Volume>,
    volume_error: Option<String>,
    output: Option<String>,
}

/// État relu à l'ouverture du panneau ; `None` : indisponible (pas de sortie audio, pas d'adaptateur Bluetooth).
#[derive(Serialize)]
pub struct PcState {
    #[serde(flatten)]
    sound: Sound,
    bluetooth: Option<bool>,
    wifi: Option<bool>,
}

static LAST_ERR: Mutex<Option<String>> = Mutex::new(None);

/// Journalise une erreur du son (une fois tant qu'elle ne change pas) et la rend telle quelle.
fn logged<T>(r: Result<T, String>) -> Result<T, String> {
    audio::warn_changed(&LAST_ERR, &r);
    r
}

#[tauri::command(async)]
pub fn pc_sound() -> Sound {
    match logged(Win32Pc.volume()) {
        Ok(v) => Sound { volume: Some(v), volume_error: None, output: audio::output_name() },
        Err(e) => Sound { volume: None, volume_error: Some(e), output: None },
    }
}

#[tauri::command(async)]
pub fn pc_state() -> PcState {
    PcState { sound: pc_sound(), bluetooth: Win32Pc.bluetooth().ok().flatten(), wifi: Win32Pc.wifi().ok().flatten() }
}

/// Régler un niveau rétablit le son, comme le curseur de Windows.
#[tauri::command(async)]
pub fn pc_set_volume(percent: u8) -> Result<(), String> {
    logged(Win32Pc.set_volume(percent).and_then(|_| Win32Pc.set_mute(false)))
}

#[tauri::command(async)]
pub fn pc_set_mute(muted: bool) -> Result<(), String> {
    logged(Win32Pc.set_mute(muted))
}

/// Ligne du mélangeur : l'appli et son icône (PNG en data URI, absente pour les sons système).
#[derive(Serialize)]
pub struct AppRow {
    #[serde(flatten)]
    app: AppAudio,
    icon: Option<String>,
}

#[tauri::command(async)]
pub fn pc_apps() -> Result<Vec<AppRow>, String> {
    let apps = logged(audio::apps())?;
    Ok(apps.into_iter().map(|(app, path)| AppRow { icon: path.and_then(|p| super::icons::exe_icon(&p)), app }).collect())
}

#[tauri::command(async)]
pub fn pc_outputs() -> Result<Vec<audio::Output>, String> {
    logged(audio::outputs())
}

#[tauri::command(async)]
pub fn pc_set_output(id: String, percent: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    logged(audio::set_output(&id, percent, muted.or(percent.map(|_| false))))
}

/// Régler un niveau rétablit le son de l'appli, comme le mélangeur de Windows.
#[tauri::command(async)]
pub fn pc_set_app(key: String, percent: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    logged(audio::set_app(&key, percent, muted.or(percent.map(|_| false))))
}

#[tauri::command(async)]
pub fn pc_set_bluetooth(on: bool) -> Result<(), String> {
    Win32Pc.set_bluetooth(on)
}

#[tauri::command(async)]
pub fn pc_set_wifi(on: bool) -> Result<(), String> {
    Win32Pc.set_wifi(on)
}

/// Sortie par défaut de Windows ; la liste (`pc_outputs`) est relue ensuite par l'interface.
#[tauri::command(async)]
pub fn pc_set_default_output(id: String) -> Result<(), String> {
    logged(Win32Pc.set_default_output(&id))
}

/// Pages de Paramètres sans API fiable (Ne pas déranger, Éclairage nocturne) : liste fermée, pas d'URL libre.
#[tauri::command(async)]
pub fn pc_open_setting(page: String) -> Result<(), String> {
    match page.as_str() {
        "notifications" | "nightlight" => {
            crate::launch::open_url(&format!("ms-settings:{page}"));
            Ok(())
        }
        _ => Err("page de Paramètres inconnue".into()),
    }
}

#[tauri::command(async)]
pub fn pc_task_manager() -> Result<(), String> {
    Win32Pc.task_manager()
}

#[tauri::command(async)]
pub fn pc_windows_settings() {
    crate::launch::open_url("ms-settings:");
}

/// L'interface demande une confirmation avant veille, redémarrage et extinction.
#[tauri::command(async)]
pub fn pc_power(action: Power) -> Result<(), String> {
    Win32Pc.power(action)
}


static ALERTED: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);

/// Lit les batteries et signale par la pilule une manette sous 15 % (une fois par charge ; rien en plein écran).
fn batteries(app: &tauri::AppHandle) -> Result<Vec<Battery>, String> {
    use tauri::Emitter;
    let list = Win32Pc.batteries()?;
    if !crate::fullscreen::active() {
        for b in core_pc::low_gamepads(ALERTED.lock().get_or_insert_with(Default::default), &list) {
            let _ = app.emit_to("pill", "oniris://toast", serde_json::json!({ "text": format!("{} : batterie faible ({} %)", b.name, b.percent) }));
        }
    }
    Ok(list)
}

#[tauri::command(async)]
pub fn pc_batteries(app: tauri::AppHandle) -> Result<Vec<Battery>, String> {
    batteries(&app)
}

/// Panneau fermé : seule la vérification d'alerte tourne, toutes les 5 minutes (requête locale en cache, quelques ms).
pub fn start(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            let a = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || batteries(&a)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    /// Lecture seule des batteries de cette machine : `cargo test -p oniris --lib -- --ignored batteries_reelles --nocapture`.
    #[test]
    #[ignore]
    fn batteries_reelles() {
        use oniris_core::general::pc::PcControl;
        let t = std::time::Instant::now();
        println!("{:#?} en {:?}", super::Win32Pc.batteries(), t.elapsed());
        println!("nœuds avec batterie (connectés ou non) : {:?}", super::battery_nodes().map(|v| v.into_iter().map(|(_, p)| p).collect::<Vec<_>>()));
    }
}
