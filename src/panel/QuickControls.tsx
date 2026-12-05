import { Fragment, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import { Activity, BatteryFull, BatteryLow, BatteryMedium, BatteryWarning, Bell, Bluetooth, BluetoothOff, Gamepad2, Lock, Moon, SunMoon, Wifi, WifiOff, Power, PowerOff, RotateCcw, SlidersHorizontal, Volume2, VolumeX } from "lucide-react";
import { invoke, ipc } from "../lib/ipc";
import { orderHeader, useSettings } from "../lib/settings";
import { usePanelStore } from "./store";
import { Mixer } from "./Mixer";
import { OutputPicker } from "./OutputPicker";
import "./quick.css";

/** Miroirs de `modules::pc::{Sound, PcState, AppRow}`, `modules::audio::Output` et `oniris_core::general::pc::Power`. */
export type Sound = { volume: { percent: number; muted: boolean } | null; volume_error?: string | null; output?: string | null };
export type PcState = Sound & { bluetooth: boolean | null; wifi?: boolean | null };
export type AppRow = { key: string; name: string; percent: number; muted: boolean; active: boolean; icon: string | null };
export type Output = { id: string; name: string; percent: number; muted: boolean; default: boolean };
export type PowerAction = "lock" | "sleep" | "restart" | "shutdown";
/** Miroir de `oniris_core::general::pc::Battery`. */
export type Battery = { name: string; percent: number; gamepad: boolean; approx: boolean };

/** Action discrète réussie : Rust décide du repli du panneau (réglage « commande directe / contrôle rapide », punaise). */
const quick = <T,>(p: Promise<T>): Promise<T> => p.then((r) => { void ipc.panelQuickDone().catch(() => {}); return r; });

export const pcIpc = {
  state: () => invoke<PcState>("pc_state"),
  sound: () => invoke<Sound>("pc_sound"),
  apps: () => invoke<AppRow[]>("pc_apps"),
  setApp: (key: string, percent: number | null, muted: boolean | null) => invoke<void>("pc_set_app", { key, percent, muted }),
  outputs: () => invoke<Output[]>("pc_outputs"),
  setOutput: (id: string, percent: number | null, muted: boolean | null) => invoke<void>("pc_set_output", { id, percent, muted }),
  setVolume: (percent: number) => invoke<void>("pc_set_volume", { percent }),
  setMute: (muted: boolean) => quick(invoke<void>("pc_set_mute", { muted })),
  setBluetooth: (on: boolean) => quick(invoke<void>("pc_set_bluetooth", { on })),
  setWifi: (on: boolean) => quick(invoke<void>("pc_set_wifi", { on })),
  setDefaultOutput: (id: string) => quick(invoke<void>("pc_set_default_output", { id })),
  /** Pages de Paramètres sans API fiable : Ne pas déranger et Éclairage nocturne. */
  openSetting: (page: "notifications" | "nightlight") => quick(invoke<void>("pc_open_setting", { page })),
  taskManager: () => quick(invoke<void>("pc_task_manager")),
  windowsSettings: () => quick(invoke<void>("pc_windows_settings")),
  power: (action: PowerAction) => invoke<void>("pc_power", { action }),
  batteries: () => invoke<Battery[]>("pc_batteries"),
};

/** Une écriture en vol au plus ; la dernière valeur demandée part à la fin de la précédente (curseur qu'on glisse). */
export function latest<T>(send: (v: T) => Promise<unknown>, onError: (e: unknown) => void) {
  let busy = false;
  let next: { v: T } | null = null;
  const push = (v: T): void => {
    if (busy) { next = { v }; return; }
    busy = true;
    send(v).catch(onError).finally(() => {
      busy = false;
      const n = next;
      next = null;
      if (n) push(n.v);
    });
  };
  return { push, busy: () => busy };
}

/** Molette sur un curseur : ±`by` %, sans faire défiler le panneau (écouteur non passif, React les rend passifs). */
export function useWheelStep(ref: RefObject<HTMLElement | null>, step: (delta: number) => void, by = 2) {
  const cb = useRef(step);
  cb.current = step;
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if ((el as HTMLInputElement).disabled || e.deltaY === 0) return;
      e.preventDefault();
      cb.current(e.deltaY < 0 ? by : -by);
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [ref, by]);
}

/** Relecture toutes les 3 s tant que `on` (le volume a pu changer ailleurs : clavier, Windows, casque). */
export function usePoll(on: boolean, load: () => void, ms = 3000) {
  const cb = useRef(load);
  cb.current = load;
  useEffect(() => {
    if (!on) return;
    cb.current();
    const t = setInterval(() => cb.current(), ms);
    return () => clearInterval(t);
  }, [on, ms]);
}

export const clamp = (n: number) => Math.max(0, Math.min(100, Math.round(n)));

const POWER: { action: PowerAction; label: string; confirm?: string; Icon: typeof Lock }[] = [
  { action: "lock", label: "Verrouiller", Icon: Lock },
  { action: "sleep", label: "Veille", confirm: "Confirmer la veille", Icon: Moon },
  { action: "restart", label: "Redémarrer", confirm: "Confirmer le redémarrage", Icon: RotateCcw },
  { action: "shutdown", label: "Éteindre", confirm: "Confirmer l'extinction", Icon: PowerOff },
];

function PowerMenu({ onError }: { onError: (e: unknown) => void }) {
  const [open, setOpen] = useState(false);
  const [armed, setArmed] = useState<PowerAction | null>(null);
  const wrap = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!armed) return;
    const t = setTimeout(() => setArmed(null), 4000); // une confirmation oubliée ne reste pas armée
    return () => clearTimeout(t);
  }, [armed]);
  useEffect(() => {
    if (open) wrap.current?.querySelector<HTMLElement>(".qc-menu button")?.focus();
    else setArmed(null);
  }, [open]);
  const pick = (p: (typeof POWER)[number]) => {
    if (p.confirm && armed !== p.action) return setArmed(p.action);
    setOpen(false);
    pcIpc.power(p.action).catch(onError);
  };
  return (
    <div className="qc-power" ref={wrap} onBlur={(e) => { if (!wrap.current?.contains(e.relatedTarget as Node | null)) setOpen(false); }} onKeyDown={(e) => { if (e.key === "Escape" && open) { e.stopPropagation(); setOpen(false); wrap.current?.querySelector<HTMLElement>(".qc-btn")?.focus(); } }}>
      <button type="button" className="qc-btn" aria-label="Alimentation" title="Alimentation" aria-expanded={open} aria-haspopup="true" onClick={() => setOpen(!open)}><Power size={14} /></button>
      {open && (
        <div className="qc-menu" role="group" aria-label="Alimentation">
          {POWER.map((p) => (
            <button type="button" key={p.action} className={armed === p.action ? "armed" : undefined} onClick={() => pick(p)}>
              <p.Icon size={13} />{armed === p.action ? p.confirm : p.label}
            </button>
          ))}
          <span className="qc-sr" aria-live="polite">{armed ? "Clique encore pour confirmer." : ""}</span>
        </div>
      )}
    </div>
  );
}

/** Batteries des périphériques connectés : relues à l'ouverture puis toutes les 60 s ; rien sans périphérique. */
function Batteries({ open }: { open: boolean }) {
  const [list, setList] = useState<Battery[]>([]);
  usePoll(open, () => { pcIpc.batteries().then(setList, () => setList([])); }, 60_000);
  if (list.length === 0) return null;
  return (
    <ul className="qc-bat" aria-label="Batteries">
      {list.map((b) => {
        const Icon = b.gamepad ? Gamepad2 : b.percent < 15 ? BatteryWarning : b.percent < 40 ? BatteryLow : b.percent < 75 ? BatteryMedium : BatteryFull;
        const label = `${b.name} : ${b.approx ? "environ " : ""}${b.percent} %`;
        return (
          <li key={b.name} className={b.percent < 15 ? "low" : undefined} title={label} aria-label={label}>
            <Icon size={13} aria-hidden="true" /><span aria-hidden="true">{b.percent} %</span>
          </li>
        );
      })}
    </ul>
  );
}

/** Contrôles rapides façon barre des tâches : son, Bluetooth, Gestionnaire des tâches, Paramètres, alimentation. */
export function QuickControls() {
  const open = usePanelStore((s) => s.open);
  const items = useSettings().header_items;
  const [st, setSt] = useState<PcState | null>(null);
  const [err, setErr] = useState("");
  const touched = useRef(0);
  const slider = useRef<HTMLInputElement>(null);
  const writer = useMemo(() => latest((p: number) => pcIpc.setVolume(p), (e) => setErr(String(e))), []);

  useEffect(() => {
    if (open) pcIpc.state().then(setSt).catch(() => {});
  }, [open]);
  // Pas de relecture pendant un glissé ni juste après : le curseur ne saute pas sous la souris.
  usePoll(open, () => {
    if (writer.busy() || Date.now() - touched.current < 1500) return;
    pcIpc.sound().then((s) => setSt((o) => o && { ...o, ...s })).catch(() => {});
  });
  useEffect(() => {
    if (!err) return;
    const t = setTimeout(() => setErr(""), 5000);
    return () => clearTimeout(t);
  }, [err]);

  const fail = (e: unknown) => setErr(String(e));
  const volume = st?.volume;
  const bt = st?.bluetooth;
  const wifi = st?.wifi;
  const muted = !!volume?.muted;
  const setPercent = (p: number) => {
    if (!st || !volume) return;
    touched.current = Date.now();
    setSt({ ...st, volume: { percent: p, muted: false } });
    writer.push(p);
  };
  useWheelStep(slider, (d) => { if (volume) setPercent(clamp(volume.percent + d)); });
  const why = !st ? "Lecture du son…" : volume ? `Sortie : ${st.output ?? "par défaut"}` : `Son indisponible : ${st.volume_error ?? "aucune sortie audio"}`;
  const toggle = (on: boolean | null | undefined, name: string, noun: string, Icon: typeof Wifi, IconOff: typeof Wifi, set: (v: boolean) => void) => {
    const state = on == null ? "indisponible" : on ? "activé" : "désactivé";
    return (
      <button type="button" className={`qc-btn${on ? " on" : ""}`} disabled={on == null} aria-pressed={!!on}
        aria-label={`${name} : ${state}`} title={on == null ? noun : `${name} : ${state} · clic pour ${on ? "désactiver" : "activer"}`}
        onClick={() => on != null && set(!on)}>
        {on ? <Icon size={14} /> : <IconOff size={14} />}
      </button>
    );
  };
  const nodes: Record<string, ReactNode> = {
    sound: (
      <div className="qc-sound" title={why}>
        <button type="button" className={`qc-btn${volume && !muted ? " on" : ""}`} disabled={!volume} aria-pressed={!muted}
          aria-label={`Son : ${muted ? "coupé" : "activé"}`}
          onClick={() => { if (!volume) return; touched.current = Date.now(); setSt({ ...st!, volume: { ...volume, muted: !muted } }); pcIpc.setMute(!muted).catch(fail); }}>
          {muted ? <VolumeX size={14} /> : <Volume2 size={14} />}
        </button>
        <input ref={slider} type="range" className="qc-vol" min={0} max={100} step={1} disabled={!volume} aria-label="Volume" aria-valuetext={`${volume?.percent ?? 0} %`}
          aria-description={why} value={volume?.percent ?? 0} style={{ "--v": `${volume?.percent ?? 0}%` } as CSSProperties}
          onChange={(e) => setPercent(Number(e.target.value))} />
        <span className="qc-pct" aria-hidden="true">{volume ? volume.percent : "–"}</span>
      </div>
    ),
    mixer: <Mixer open={open} onError={fail} />,
    bluetooth: toggle(bt, "Bluetooth", "Aucun adaptateur Bluetooth", Bluetooth, BluetoothOff, (v) => {
      setSt({ ...st!, bluetooth: v });
      pcIpc.setBluetooth(v).catch((e) => { setSt((s) => s && { ...s, bluetooth: !v }); fail(e); });
    }),
    wifi: toggle(wifi, "Wi-Fi", "Aucun adaptateur Wi-Fi", Wifi, WifiOff, (v) => {
      setSt({ ...st!, wifi: v });
      pcIpc.setWifi(v).catch((e) => { setSt((s) => s && { ...s, wifi: !v }); fail(e); });
    }),
    output: <OutputPicker open={open} onError={fail} onChanged={() => pcIpc.sound().then((s) => setSt((o) => o && { ...o, ...s })).catch(() => {})} />,
    // Pas d'API fiable pour ces deux réglages (clés de registre/WNF non documentées) : raccourcis vers la bonne page de Paramètres.
    dnd: <button type="button" className="qc-btn" aria-label="Ne pas déranger (Paramètres)" title="Ne pas déranger : ouvre les paramètres de notifications" onClick={() => pcIpc.openSetting("notifications").catch(fail)}><Bell size={14} /></button>,
    nightlight: <button type="button" className="qc-btn" aria-label="Éclairage nocturne (Paramètres)" title="Éclairage nocturne : ouvre les paramètres d'affichage" onClick={() => pcIpc.openSetting("nightlight").catch(fail)}><SunMoon size={14} /></button>,
    tasks: <button type="button" className="qc-btn" aria-label="Gestionnaire des tâches" title="Gestionnaire des tâches" onClick={() => pcIpc.taskManager().catch(fail)}><Activity size={14} /></button>,
    winsettings: <button type="button" className="qc-btn" aria-label="Paramètres Windows" title="Paramètres Windows" onClick={() => pcIpc.windowsSettings().catch(fail)}><SlidersHorizontal size={14} /></button>,
    power: <PowerMenu onError={fail} />,
  };
  return (
    <div className="qc" role="group" aria-label="Contrôles rapides">
      <div className="qc-row">
        {orderHeader(items).filter((i) => i.visible).map((i) => <Fragment key={i.id}>{nodes[i.id]}</Fragment>)}
      </div>
      <Batteries open={open} />
      <div className="qc-err" role="status">{err}</div>
    </div>
  );
}
