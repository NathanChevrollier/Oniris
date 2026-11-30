//! Exécutions réelles des outils généraux d'IRIS (jamais appelées par les tests hors dossier temporaire : R8).
use async_trait::async_trait;
use base64::Engine;
use oniris_core::general::recycle::{restore_from, Recycler};
use oniris_core::general::shell::{ShellExec, ShellOutput, MAX_OUTPUT};
use oniris_core::apps::APPS_FOLDER;
use oniris_core::general::windows::{choose_window, find_app_windows, monitor_or_last, pick_monitor, target_rect, AppHints, Before, Found, Layout, Monitor, Placement, Rect, Spot, WinInfo, WinState, WindowControl, POLL_MS, WAIT_MS};
use windows::Win32::Foundation::HWND;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

/// Sortie en UTF-8 et sans barre de progression ; l'enveloppe ci-dessous fusionne stderr en texte (sinon CLIXML).
const PRELUDE: &str = "[Console]::OutputEncoding=[Text.Encoding]::UTF8;$ProgressPreference='SilentlyContinue';";

/// Enveloppe : sortie texte, puis code de sortie natif (`$LASTEXITCODE`) ou 1 si la dernière commande a échoué.
/// Les erreurs sont converties en texte ici : la mise en forme par défaut de PowerShell 5.1 lit la taille de la
/// console et ne rend rien sans console (machines de CI, processus sans fenêtre).
const WRAP_HEAD: &str = "$global:LASTEXITCODE=0;& { ";
const WRAP_TAIL: &str = "$global:oniris_ok = $?\n} 2>&1 | ForEach-Object { if ($_ -is [Management.Automation.ErrorRecord]) { $_.ToString() } else { $_ } } | Out-String -Width 4096; if ($global:LASTEXITCODE) { exit $global:LASTEXITCODE }; if (-not $global:oniris_ok) { exit 1 }";

pub struct RealShell;

/// Garde au plus `MAX_OUTPUT` octets puis vide le tube (le processus ne doit jamais bloquer sur un tube plein).
async fn read_capped(mut r: impl AsyncRead + Unpin) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = (&mut r).take(MAX_OUTPUT as u64).read_to_end(&mut buf).await;
    let _ = tokio::io::copy(&mut r, &mut tokio::io::sink()).await;
    buf
}

#[async_trait]
impl ShellExec for RealShell {
    async fn run(&self, command: &str, cwd: &Path, timeout: Duration) -> Result<ShellOutput, String> {
        let utf16: Vec<u8> = format!("{PRELUDE}{WRAP_HEAD}{command}\n{WRAP_TAIL}").encode_utf16().flat_map(u16::to_le_bytes).collect();
        let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
        let root = std::env::var_os("SystemRoot").ok_or("SystemRoot absente")?;
        let exe = Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let mut cmd = Command::new(exe);
        cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded])
            .current_dir(cwd)
            .env("GIT_PAGER", "cat")
            .env("PAGER", "")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "core.fsmonitor")
            .env("GIT_CONFIG_VALUE_0", "false")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let (mut child, job) = crate::job::spawn(cmd).map_err(|e| format!("lancement impossible : {e}"))?;
        let (out, err) = (child.stdout.take().ok_or("stdout")?, child.stderr.take().ok_or("stderr")?);
        let work = async { tokio::join!(child.wait(), read_capped(out), read_capped(err)) };
        match tokio::time::timeout(timeout, work).await {
            Ok((status, mut o, e)) => {
                o.extend(e);
                let mut text = String::from_utf8_lossy(&o).into_owned();
                if text.len() > MAX_OUTPUT {
                    let cut = (0..=MAX_OUTPUT).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0);
                    text.truncate(cut);
                }
                drop(job); // tue d'éventuels descendants restés vivants
                Ok(ShellOutput { exit_code: status.map_err(|e| e.to_string())?.code(), output: text, timed_out: false })
            }
            Err(_) => {
                drop(job);
                Ok(ShellOutput { exit_code: None, output: String::new(), timed_out: true })
            }
        }
    }
}

/// Le processus Oniris a-t-il un jeton élevé ? (en cas d'échec : oui, par prudence)
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: jeton ouvert puis fermé ici ; `e` et `n` vivent pendant l'appel.
    unsafe {
        let mut tok = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).is_err() {
            return true;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0u32;
        let r = GetTokenInformation(tok, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_ELEVATION>() as u32, &mut n);
        let _ = CloseHandle(tok);
        r.is_err() || e.TokenIsElevated != 0
    }
}

/// Corbeille du Shell. `FOF_WANTNUKEWARNING` s'ajoute aux drapeaux silencieux : si l'élément ne peut pas aller à la
/// Corbeille (lecteur sans Corbeille, trop gros), Windows demande au lieu de supprimer définitivement sans rien dire.
pub struct ShellRecycler;

impl Recycler for ShellRecycler {
    fn recycle(&self, p: &Path) -> Result<(), String> {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW};
        let from: Vec<u16> = p.as_os_str().encode_wide().chain([0, 0]).collect(); // liste terminée par deux zéros
        let flags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING;
        let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: flags.0 as u16, ..Default::default() };
        // SAFETY: `from` vit pendant l'appel ; les autres champs sont nuls.
        let r = unsafe { SHFileOperationW(&mut op) };
        if r != 0 || op.fAnyOperationsAborted.as_bool() {
            return Err(format!("Corbeille : échec (code {r})"));
        }
        Ok(())
    }
    fn restore(&self, original: &Path, deleted_after_ms: i64) -> Result<(), String> {
        let drive = original.to_string_lossy().get(..2).ok_or("lecteur inconnu")?.to_string();
        restore_from(&Path::new(&format!(r"{drive}\$Recycle.Bin")).join(user_sid()?), original, deleted_after_ms)
    }
}

/// SID de l'utilisateur courant (`S-1-5-21-…`) : nom de son dossier dans `$Recycle.Bin`.
fn user_sid() -> Result<String, String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: jeton fermé ici ; `buf` (aligné, 512 octets ≥ TOKEN_USER + SID) vit tant qu'on lit `tu` ; chaîne libérée par LocalFree.
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).map_err(|e| e.to_string())?;
        let mut buf = [0u64; 64];
        let mut n = 0u32;
        let r = GetTokenInformation(tok, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut n);
        let _ = CloseHandle(tok);
        r.map_err(|e| e.to_string())?;
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut s = PWSTR::null();
        ConvertSidToStringSidW(tu.User.Sid, &mut s).map_err(|e| e.to_string())?;
        let out = s.to_string().map_err(|e| e.to_string());
        let _ = LocalFree(Some(HLOCAL(s.0.cast())));
        out
    }
}

/// Fenêtres des applications de l'inventaire, reconnues par `find_app_windows` (AUMID, exécutable, produit, titre).
pub struct Win32Windows;

/// Ce que dit un raccourci `.lnk` (lu sans résolution : sa cible n'est jamais touchée).
#[derive(Debug, Default)]
struct Lnk {
    target: PathBuf,
    args: String,
    aumid: String,
}

/// `System.AppUserModel.ID`.
const PKEY_AUMID: windows::Win32::Foundation::PROPERTYKEY = windows::Win32::Foundation::PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

fn wide_str(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

/// AppUserModelID d'un magasin de propriétés (raccourci ou fenêtre).
fn store_aumid(store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore) -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
    // SAFETY: variant lu puis effacé ; chaîne allouée par COM, libérée ici.
    unsafe {
        let mut v = store.GetValue(&PKEY_AUMID).ok()?;
        let s = PropVariantToStringAlloc(&v);
        let _ = PropVariantClear(&mut v);
        let s = s.ok()?;
        let out = s.to_string().ok();
        CoTaskMemFree(Some(s.0 as _));
        out.filter(|s| !s.is_empty())
    }
}

fn read_lnk(lnk: &str) -> Result<Lnk, String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STGM_READ};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    // SAFETY: COM initialisé (et rendu) sur ce fil ; `buf` vit pendant les lectures.
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = (|| -> windows::core::Result<Lnk> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?.Load(&HSTRING::from(lnk), STGM_READ)?;
            let mut buf = vec![0u16; 4096];
            let target = link.GetPath(&mut buf, std::ptr::null_mut(), 0).map(|_| PathBuf::from(wide_str(&buf))).unwrap_or_default();
            buf.fill(0);
            let args = link.GetArguments(&mut buf).map(|_| wide_str(&buf)).unwrap_or_default();
            let aumid = link.cast::<IPropertyStore>().ok().and_then(|s| store_aumid(&s)).unwrap_or_default();
            Ok(Lnk { target, args, aumid })
        })();
        if init {
            CoUninitialize();
        }
        r.map_err(|e| format!("raccourci illisible : {e}"))
    }
}

/// Indices d'identification de l'application : AppID de sa clé, ou cible, arguments et AUMID de son raccourci.
fn hints(app_key: &str, title: &str) -> AppHints {
    let mut h = AppHints::from_key(app_key, title);
    if app_key.to_lowercase().ends_with(".lnk") {
        if let Ok(l) = read_lnk(app_key) {
            h.target = l.target.to_string_lossy().into_owned();
            h.args = l.args;
            if h.aumid.is_empty() {
                h.aumid = l.aumid;
            }
        }
    }
    h
}

/// Image (chemin complet) et AUMID (applis empaquetées) du processus `pid`.
fn process_info(pid: u32) -> (String, String) {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: poignée fermée ici ; tampons locaux bornés par leur longueur.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return Default::default() };
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let exe = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).map(|_| String::from_utf16_lossy(&buf[..n as usize])).unwrap_or_default();
        let mut id = [0u16; 512];
        let mut n = id.len() as u32;
        let aumid = if GetApplicationUserModelId(h, &mut n, Some(PWSTR(id.as_mut_ptr()))) == ERROR_SUCCESS { wide_str(&id) } else { String::new() };
        let _ = CloseHandle(h);
        (exe, aumid)
    }
}

/// `product_name` mémorisé par exécutable : la liste des fenêtres du panneau est relevée toutes les secondes.
fn product_cached(exe: &str) -> String {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    static CACHE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
    if let Some(p) = CACHE.lock().ok().and_then(|c| c.get(exe).cloned()) {
        return p;
    }
    let p = product_name(exe);
    if let Ok(mut c) = CACHE.lock() {
        if c.len() < 500 {
            c.insert(exe.to_string(), p.clone());
        }
    }
    p
}

/// Nom de produit de l'exécutable (sinon sa description), d'après ses informations de version.
fn product_name(exe: &str) -> String {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    if exe.is_empty() {
        return String::new();
    }
    let path = HSTRING::from(exe);
    // SAFETY: `data` dimensionné par Windows ; les pointeurs rendus par VerQueryValueW pointent dans `data`, bornés par `n`.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return String::new();
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).is_err() {
            return String::new();
        }
        let query = |sub: &str| -> Option<(*mut core::ffi::c_void, u32)> {
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            VerQueryValueW(data.as_ptr().cast(), &HSTRING::from(sub), &mut p, &mut n).as_bool().then_some((p, n)).filter(|(p, n)| !p.is_null() && *n > 0)
        };
        let Some((p, n)) = query(r"\VarFileInfo\Translation") else { return String::new() };
        let langs = std::slice::from_raw_parts(p as *const u16, (n as usize / 2).min(2));
        let [lang, cp] = langs else { return String::new() };
        for field in ["ProductName", "FileDescription"] {
            if let Some((p, n)) = query(&format!(r"\StringFileInfo\{lang:04x}{cp:04x}\{field}")) {
                let s = wide_str(std::slice::from_raw_parts(p as *const u16, n as usize));
                if !s.trim().is_empty() {
                    return s.trim().to_string();
                }
            }
        }
        String::new()
    }
}

/// AppUserModelID déclaré par la fenêtre elle-même (Store, beaucoup d'applis Electron).
fn window_aumid(h: HWND) -> Option<String> {
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    // SAFETY: simple lecture des propriétés d'une fenêtre existante.
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(h) }.ok()?;
    store_aumid(&store)
}

/// Fenêtres de premier niveau sans propriétaire des autres processus, hors fenêtres d'outil et du bureau (barre
/// des tâches…), dans l'ordre de Z. Produit et AUMID de fenêtre : seulement pour les fenêtres visibles.
fn snapshot() -> Vec<WinInfo> {
    use std::collections::HashMap;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, GWL_EXSTYLE, GW_OWNER, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, WINDOWPLACEMENT, WS_EX_TOOLWINDOW};
    const SHELL: [&str; 4] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW"];
    unsafe extern "system" fn push(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` pointe le Vec ci-dessous, vivant pendant `EnumWindows`.
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    // SAFETY: rappel synchrone ; `all` survit à l'appel. COM : pour les magasins de propriétés des fenêtres.
    let init = unsafe {
        let _ = EnumWindows(Some(push), LPARAM(&mut all as *mut _ as isize));
        CoInitializeEx(None, COINIT_MULTITHREADED).is_ok()
    };
    let me = std::process::id();
    // SAFETY: simple lecture.
    let fg = unsafe { GetForegroundWindow() };
    let mut procs: HashMap<u32, (String, String, Option<String>)> = HashMap::new();
    let mut out = vec![];
    for h in all {
        let mut pid = 0;
        // SAFETY: simples lectures sur une fenêtre (disparue : 0 ou erreur, la fenêtre est alors ignorée).
        let (owned, tool, visible) = unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
            (GetWindow(h, GW_OWNER).is_ok(), GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0, IsWindowVisible(h).as_bool())
        };
        if pid == 0 || pid == me || owned || tool {
            continue;
        }
        let mut class = [0u16; 64];
        // SAFETY: tampon local de taille connue.
        let n = unsafe { GetClassNameW(h, &mut class) }.max(0) as usize;
        if SHELL.contains(&String::from_utf16_lossy(&class[..n]).as_str()) {
            continue;
        }
        let (mut cloaked, mut r) = (0u32, RECT::default());
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // SAFETY: sorties locales de taille connue.
        let placed = unsafe {
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
            let _ = GetWindowRect(h, &mut r);
            GetWindowPlacement(h, &mut wp).is_ok()
        };
        let state = match wp.showCmd {
            c if placed && c == SW_SHOWMINIMIZED.0 as u32 => WinState::Min,
            c if placed && c == SW_SHOWMAXIMIZED.0 as u32 => WinState::Max,
            _ => WinState::Normal,
        };
        // Réduite, la fenêtre est hors écran : on garde sa position normale.
        let r = if state == WinState::Min { wp.rcNormalPosition } else { r };
        let p = procs.entry(pid).or_insert_with(|| {
            let (exe, aumid) = process_info(pid);
            (exe, aumid, None)
        });
        if visible && p.2.is_none() {
            p.2 = Some(product_cached(&p.0));
        }
        let aumid = visible.then(|| window_aumid(h)).flatten().unwrap_or_else(|| p.1.clone());
        out.push(WinInfo {
            id: h.0 as isize,
            pid,
            exe: p.0.clone(),
            product: p.2.clone().unwrap_or_default(),
            aumid,
            title: window_text(h),
            visible,
            cloaked: cloaked != 0,
            area: i64::from((r.right - r.left).max(0)) * i64::from((r.bottom - r.top).max(0)),
            rect: Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom },
            state,
            foreground: h == fg,
        });
    }
    if init {
        // SAFETY: rend l'initialisation faite plus haut sur ce fil.
        unsafe { CoUninitialize() };
    }
    out
}

fn window_text(h: HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    let mut buf = [0u16; 512];
    // SAFETY: tampon local de taille connue ; fenêtre disparue : 0 caractère.
    let n = unsafe { GetWindowTextW(h, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

/// Fenêtres affichées de l'application (la meilleure d'abord) ; vide si fermée ou dans la zone de notification.
fn shown_windows(app: &AppHints) -> Vec<isize> {
    match find_app_windows(&snapshot(), app) {
        Found::Windows(v) => v,
        _ => vec![],
    }
}

/// Relance l'application comme `apps.launch` (clé venue de l'inventaire) : ramène en général sa fenêtre cachée.
fn relaunch(app_key: &str) {
    if app_key.starts_with(APPS_FOLDER) {
        let _ = crate::launch::spawn_detached("explorer.exe", &[app_key.to_string()], None);
    } else {
        crate::launch::open_path(Path::new(app_key));
    }
}

/// Fenêtre principale ouverte ; réduite dans la zone de notification : relance puis attend sa fenêtre.
fn main_window(app_key: &str, app: &AppHints) -> Result<HWND, String> {
    match find_app_windows(&snapshot(), app) {
        Found::Windows(v) => Ok(hwnd(v[0])),
        Found::Closed => Err("aucune fenêtre ouverte pour cette application".into()),
        Found::InTray => {
            relaunch(app_key);
            wait_window(app, &Before::default()).map_err(|_| format!("{} est réduit dans la zone de notification et n'a pas rouvert sa fenêtre", app.title))
        }
    }
}

fn hwnd(id: isize) -> HWND {
    HWND(id as *mut _)
}

/// Fenêtre au premier plan, sauf si c'est Oniris (le panneau d'où part la demande ne reprend pas la main).
fn foreground_other() -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    // SAFETY: simples lectures ; aucune fenêtre au premier plan : poignée nulle, pid 0.
    let h = unsafe { GetForegroundWindow() };
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    (!h.is_invalid() && pid != 0 && pid != std::process::id()).then_some(h.0 as isize)
}

fn monitors() -> Vec<Monitor> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    let rect = |r: RECT| Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    unsafe extern "system" fn push(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        // SAFETY: `l` pointe le Vec ci-dessous, vivant pendant `EnumDisplayMonitors`.
        unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m) };
        true.into()
    }
    let mut hs: Vec<HMONITOR> = vec![];
    // SAFETY: rappel synchrone ; `hs` survit à l'appel.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(push), LPARAM(&mut hs as *mut _ as isize)) };
    hs.into_iter()
        .filter_map(|m| {
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            // SAFETY: `info` local, taille renseignée.
            unsafe { GetMonitorInfoW(m, &mut info) }.as_bool().then(|| Monitor { area: rect(info.rcMonitor), work: rect(info.rcWork) })
        })
        .collect()
}

/// Nouvelle fenêtre de l'application (ou, instance unique, sa fenêtre existante), sondée jusqu'à `WAIT_MS`.
fn wait_window(app: &AppHints, before: &Before) -> Result<HWND, String> {
    let start = std::time::Instant::now();
    loop {
        let now = shown_windows(app);
        let waited = start.elapsed().as_millis() as u64;
        if let Some(h) = choose_window(&before.windows, &now, waited) {
            return Ok(hwnd(h));
        }
        if waited >= WAIT_MS {
            return Err("sa fenêtre n'est pas apparue à temps".into());
        }
        std::thread::sleep(Duration::from_millis(POLL_MS));
    }
}

// shortcut: les bordures invisibles de Windows 10/11 laissent ~7 px de marge aux moitiés ; passer par DWM si ça gêne.
fn move_window(h: HWND, p: Placement, keep_focus: bool) -> Result<(), String> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsZoomed, SetWindowPos, ShowWindow, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE};
    let m = pick_monitor(&monitors(), p.screen)?;
    // SAFETY: appels sur une fenêtre existante (au pire fermée entre-temps : échec sans effet).
    unsafe {
        if IsIconic(h).as_bool() || IsZoomed(h).as_bool() {
            // Une fenêtre maximisée ne se déplace pas : on la restaure d'abord.
            let _ = ShowWindow(h, if keep_focus { SW_SHOWNOACTIVATE } else { SW_RESTORE });
        }
        let mut cur = RECT::default();
        GetWindowRect(h, &mut cur).map_err(|e| format!("fenêtre illisible : {e}"))?;
        let t = target_rect(m.work, p.layout, (cur.right - cur.left, cur.bottom - cur.top));
        let flags = SWP_NOZORDER | if keep_focus { SWP_NOACTIVATE } else { SET_WINDOW_POS_FLAGS(0) };
        // Deux fois : en changeant d'écran, la fenêtre peut se redimensionner pour le DPI du nouvel écran.
        for _ in 0..2 {
            SetWindowPos(h, None, t.left, t.top, t.right - t.left, t.bottom - t.top, flags).map_err(|e| format!("Windows a refusé de déplacer la fenêtre : {e}"))?;
        }
        let _ = ShowWindow(h, match (p.layout, keep_focus) {
            (Layout::Full, _) => SW_MAXIMIZE,
            (_, true) => SW_SHOWNOACTIVATE,
            _ => SW_SHOW,
        });
    }
    Ok(())
}

/// Pose `h` selon `s` sur l'écran `m`, sans prendre le focus (maximisée : `SW_MAXIMIZE` peut l'activer).
fn apply_spot(h: HWND, m: Monitor, s: &Spot) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsZoomed, SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE};
    let t = s.rect(m.work);
    // SAFETY: appels sur une fenêtre existante (au pire fermée entre-temps : échec sans effet).
    unsafe {
        if IsIconic(h).as_bool() || IsZoomed(h).as_bool() {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        // Deux fois : en changeant d'écran, la fenêtre peut se redimensionner pour le DPI du nouvel écran.
        for _ in 0..2 {
            SetWindowPos(h, None, t.left, t.top, t.right - t.left, t.bottom - t.top, SWP_NOZORDER | SWP_NOACTIVATE).map_err(|e| format!("Windows a refusé de déplacer la fenêtre : {e}"))?;
        }
        let _ = match s.state {
            WinState::Max => ShowWindow(h, SW_MAXIMIZE),
            WinState::Min => ShowWindow(h, SW_SHOWMINNOACTIVE),
            WinState::Normal => Default::default(),
        };
    }
    Ok(())
}

/// Fenêtre de la liste du panneau : l'interface ne peut désigner aucune autre fenêtre.
fn listed(id: isize) -> Result<HWND, String> {
    let wins = snapshot();
    if oniris_core::workspaces::taskbar_windows(&wins).iter().any(|w| w.id == id) { Ok(hwnd(id)) } else { Err("cette fenêtre n'existe plus".into()) }
}

/// Rend le premier plan à `target`. Windows le refuse à un processus qui n'a pas reçu la dernière entrée : notre
/// frappe neutre (0xE8, marquée donc ignorée par notre crochet, sans effet dans les applications) lève ce verrou ;
/// repli : partager un instant la file d'entrée du premier plan actuel.
fn give_foreground(target: HWND) -> bool {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow};
    // SAFETY: appels sur des fenêtres existantes ; l'attache des files est toujours défaite.
    unsafe {
        if !IsWindow(Some(target)).as_bool() {
            return false;
        }
        if GetForegroundWindow() == target {
            return true;
        }
        let keys = [crate::hotkey::marked_key(0xE8, KEYBD_EVENT_FLAGS(0)), crate::hotkey::marked_key(0xE8, KEYEVENTF_KEYUP)];
        SendInput(&keys, size_of::<INPUT>() as i32);
        if !SetForegroundWindow(target).as_bool() {
            let (fg, me) = (GetWindowThreadProcessId(GetForegroundWindow(), None), GetCurrentThreadId());
            if fg != 0 && fg != me && AttachThreadInput(fg, me, true).as_bool() {
                let _ = SetForegroundWindow(target);
                let _ = AttachThreadInput(fg, me, false);
            }
        }
        GetForegroundWindow() == target
    }
}

impl WindowControl for Win32Windows {
    fn list(&self) -> Vec<WinInfo> {
        snapshot()
    }
    fn monitors(&self) -> Vec<Monitor> {
        monitors()
    }
    fn hints(&self, app_key: &str, title: &str) -> AppHints {
        hints(app_key, title)
    }
    fn activate(&self, id: isize) -> Result<(), String> {
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindow, SW_RESTORE};
        let h = listed(id)?;
        // SAFETY: fenêtre existante (vérifiée à l'instant) ; au pire fermée entre-temps : échec sans effet.
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
        }
        if give_foreground(h) { Ok(()) } else { Err("Windows a refusé le premier plan".into()) }
    }
    fn close_window(&self, id: isize) -> Result<(), String> {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
        let h = listed(id)?;
        // SAFETY: simple message posté ; jamais TerminateProcess.
        unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }.map_err(|e| e.to_string())
    }
    fn arrange(&self, app_key: &str, title: &str, spots: &[Spot], wait: bool) -> Result<usize, String> {
        let app = hints(app_key, title);
        let mut ids = shown_windows(&app);
        if wait {
            let start = std::time::Instant::now();
            while ids.is_empty() {
                if start.elapsed().as_millis() as u64 >= WAIT_MS {
                    return Err("sa fenêtre n'est pas apparue à temps".into());
                }
                std::thread::sleep(Duration::from_millis(POLL_MS));
                ids = shown_windows(&app);
            }
            // Les applis à plusieurs fenêtres ouvrent les suivantes un instant plus tard.
            std::thread::sleep(Duration::from_millis(1000));
            ids = shown_windows(&app);
        }
        if ids.is_empty() {
            return Err("aucune fenêtre ouverte".into());
        }
        let ms = monitors();
        let mut placed = 0;
        for (h, s) in ids.into_iter().zip(spots) {
            apply_spot(hwnd(h), monitor_or_last(&ms, s.screen)?, s)?;
            placed += 1;
        }
        Ok(placed)
    }
    fn before(&self, app_key: &str, title: &str) -> Before {
        Before { windows: shown_windows(&hints(app_key, title)), foreground: foreground_other() }
    }
    fn place(&self, app_key: &str, title: &str, placement: Option<Placement>, before: Option<&Before>, keep_focus: bool) -> Result<bool, String> {
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let fg = match before {
            Some(b) => b.foreground,
            None => foreground_other(),
        };
        let app = hints(app_key, title);
        let h = match before {
            Some(b) => wait_window(&app, b)?,
            None => main_window(app_key, &app)?,
        };
        if let Some(p) = placement {
            move_window(h, p, keep_focus)?;
        }
        let Some(f) = fg.map(hwnd).filter(|_| keep_focus) else { return Ok(true) };
        let mut ok = give_foreground(f);
        if before.is_some() {
            // L'application qui finit de démarrer peut reprendre le premier plan juste après : on veille une seconde.
            for _ in 0..4 {
                std::thread::sleep(Duration::from_millis(250));
                // SAFETY: simple lecture.
                if unsafe { GetForegroundWindow() } == h && h != f {
                    ok = give_foreground(f);
                }
            }
        }
        Ok(ok)
    }

    fn focus(&self, app_key: &str, title: &str) -> Result<(), String> {
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindow, SW_RESTORE};
        let h = main_window(app_key, &hints(app_key, title))?;
        // SAFETY: appels sur une fenêtre existante (au pire déjà fermée : échec sans effet).
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
        }
        if !give_foreground(h) {
            return Err("Windows a refusé le premier plan".into());
        }
        Ok(())
    }
    fn close(&self, app_key: &str, title: &str) -> Result<(), String> {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
        let ws = match find_app_windows(&snapshot(), &hints(app_key, title)) {
            Found::Windows(v) => v,
            Found::InTray => return Err(format!("{title} est réduit dans la zone de notification : aucune fenêtre à fermer")),
            Found::Closed => return Err("aucune fenêtre ouverte pour cette application".into()),
        };
        for h in ws {
            // SAFETY: simple message posté ; jamais TerminateProcess.
            unsafe { PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    async fn run(cmd: &str, secs: u64) -> ShellOutput {
        let t = tempfile::tempdir().unwrap();
        RealShell.run(cmd, t.path(), Duration::from_secs(secs)).await.unwrap()
    }

    #[tokio::test]
    async fn rend_l_unicode() {
        let o = run("Write-Output 'é'", 30).await;
        assert_eq!(o.output.trim(), "é");
        assert_eq!(o.exit_code, Some(0));
    }

    #[tokio::test]
    async fn erreur_en_texte_brut() {
        let o = run(r"Get-Item C:\nope_zz", 30).await;
        assert!(!o.output.contains("CLIXML") && o.output.contains("nope_zz"), "{}", o.output);
    }

    #[tokio::test]
    async fn codes_de_sortie() {
        assert_eq!(run("cmd /c exit 3", 30).await.exit_code, Some(3));
        assert_eq!(run("Write-Output ok", 30).await.exit_code, Some(0));
        let o = run(r"Get-Item C:\nope_zz", 30).await;
        assert!(o.exit_code.is_some_and(|c| c != 0), "{o:?}");
    }

    #[tokio::test]
    async fn delai_depasse() {
        let t0 = Instant::now();
        let o = run("Start-Sleep 5", 1).await;
        assert!(o.timed_out);
        assert!(t0.elapsed() < Duration::from_secs(3));
    }

    /// Écrit un raccourci dans un dossier temporaire (rien d'autre n'est touché).
    fn make_lnk(dir: &Path, target: &str, args: &str) -> String {
        use windows::core::{Interface, HSTRING};
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        let p = dir.join("App.lnk").to_string_lossy().into_owned();
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(target)).unwrap();
            link.SetArguments(&HSTRING::from(args)).unwrap();
            link.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(p.as_str()), true).unwrap();
        }
        p
    }

    #[test]
    fn lit_la_cible_d_un_raccourci_sans_trouver_de_fenetre() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("absent_zz.exe");
        let lnk = make_lnk(t.path(), &exe.to_string_lossy(), "--processStart Absent_zz.exe");
        let l = read_lnk(&lnk).unwrap();
        assert_eq!(l.target.to_string_lossy().to_lowercase(), exe.to_string_lossy().to_lowercase());
        assert_eq!((l.args.as_str(), l.aumid.as_str()), ("--processStart Absent_zz.exe", ""));
        // Aucun processus n'a cette image : ni premier plan ni fermeture n'ont lieu.
        assert!(Win32Windows.focus(&lnk, "absent_zz").is_err());
        assert!(Win32Windows.close(&lnk, "absent_zz").is_err());
        // Sans exécutable (jeu .url) : recherche par titre, aucune fenêtre ne s'appelle ainsi.
        assert!(Win32Windows.focus(r"C:\x\Jeu.url", "zz titre introuvable zz").is_err());
    }

    #[test]
    fn sid_de_l_utilisateur() {
        assert!(user_sid().unwrap().starts_with("S-1-5-"));
    }

    /// Vraie Corbeille (R8 : hors des tests courants).
    #[test]
    #[ignore]
    fn vraie_corbeille_aller_retour() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("oniris_corbeille_zz.txt");
        std::fs::write(&p, "x").unwrap();
        let after = oniris_core::time_util::now_ms() - 2_000;
        ShellRecycler.recycle(&p).unwrap();
        assert!(!p.exists());
        ShellRecycler.restore(&p, after).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "x");
    }

    /// Lecture seule : fenêtres reconnues pour les applis de l'inventaire réel (rien n'est déplacé ni relancé).
    #[test]
    #[ignore]
    fn vraies_fenetres_reconnues() {
        let inv = oniris_core::apps::Inventory::default();
        inv.set(oniris_core::apps::merge_start_apps(oniris_core::apps::scan(&crate::modules::apps::shortcut_dirs()), &crate::modules::apps::start_apps_json()), 0);
        let t0 = std::time::Instant::now();
        let wins = snapshot();
        println!("RELEVE {} fenêtres en {:?}", wins.len(), t0.elapsed());
        for q in ["Discord", "Discord Canary", "Spotify", "Visual Studio Code", "Microsoft Edge", "Microsoft Teams", "Rocket League", "Explorateur de fichiers", "Paramètres", "Steam"] {
            let Some((key, title)) = inv.resolve(q) else { println!("FENETRES {q:>24} : absent de l'inventaire"); continue };
            let app = hints(&key, &title);
            let found = match find_app_windows(&wins, &app) {
                Found::Windows(v) => v.iter().filter_map(|id| wins.iter().find(|w| w.id == *id)).map(|w| format!("« {} » ({})", w.title, w.exe.rsplit('\\').next().unwrap_or_default())).collect::<Vec<_>>().join(", "),
                other => format!("{other:?}"),
            };
            println!("FENETRES {q:>24} [aumid={:?} args={:?}] -> {found}", app.aumid, app.args);
        }
    }

    /// Vraies fenêtres (R8 : hors des tests courants). `ONIRIS_TEST_LNK` : raccourci d'une application ouverte.
    #[test]
    #[ignore]
    fn vraies_fenetres_premier_plan_puis_fermeture() {
        let lnk = std::env::var("ONIRIS_TEST_LNK").expect("ONIRIS_TEST_LNK");
        Win32Windows.focus(&lnk, "").unwrap();
        Win32Windows.close(&lnk, "").unwrap();
    }

    #[tokio::test]
    async fn sortie_tronquee() {
        let o = run("Write-Output ('a' * 100000)", 30).await;
        assert_eq!(o.output.len(), MAX_OUTPUT);
    }
}
