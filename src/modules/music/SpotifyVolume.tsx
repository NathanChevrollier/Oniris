import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { Volume1, Volume2, VolumeX } from "lucide-react";
import { clamp, latest, pcIpc, usePoll, useWheelStep, type AppRow } from "../../panel/QuickControls";
import { musicIpc, type Device } from "./api";

type Fail = "premium" | "nodevice" | "other";

/** Message affiché sous les commandes ; `local` : le repli Windows est disponible. */
export const volumeNote = (f: Fail, local: boolean) =>
  f === "premium" ? (local ? "Spotify Premium est requis pour son volume interne : le curseur règle le volume Windows de Spotify." : "Spotify Premium est requis pour régler le volume de Spotify.")
  : f === "nodevice" ? "Aucun appareil Spotify actif : lance la lecture dans Spotify."
  : "Volume Spotify indisponible, réessaie.";

/**
 * Volume de Spotify à côté des commandes : celui du lecteur (Web API, appareil actif) si le compte est connecté,
 * sinon la session audio Windows de Spotify.exe. Muet Web API = 0 %, le volume d'avant revient au rétablissement.
 */
export function SpotifyVolume({ device, connected, open, onNote }: { device?: Device; connected: boolean; open: boolean; onNote: (m: string | null) => void }) {
  const [fail, setFail] = useState<Fail | null>(null);
  const [local, setLocal] = useState<AppRow | null>(null);
  const web = connected && fail !== "premium" && device?.volume != null;
  // Repli Windows relu seulement quand la Web API ne sert pas.
  usePoll(open && !web, () => { pcIpc.apps().then((a) => setLocal(a.find((x) => x.key === "spotify") ?? null), () => setLocal(null)); }, 5000);
  const mode = web ? "web" : local ? "local" : null;
  const modeRef = useRef(mode);
  modeRef.current = mode;
  const src = web ? { percent: device!.volume!, muted: device!.volume === 0 } : local ? { percent: local.percent, muted: local.muted } : null;
  const [v, setV] = useState({ percent: 0, muted: false });
  const touched = useRef(0);
  const before = useRef(50);
  const note = useRef(onNote);
  note.current = onNote;
  const writer = useMemo(() => latest(async (p: number) => {
    if (modeRef.current === "local") return pcIpc.setApp("spotify", p, null);
    const out = await musicIpc.volume(p);
    if ("Failed" in out) throw new Error(out.Failed.error);
    setFail(null);
  }, (e) => {
    const msg = e instanceof Error ? e.message : String(e);
    setFail(msg.includes("Premium") ? "premium" : msg.includes("Ouvre Spotify") ? "nodevice" : "other");
  }), []);
  useEffect(() => { note.current(fail ? volumeNote(fail, local != null) : null); }, [fail, local]);
  const [sp, sm] = [src?.percent, src?.muted];
  useEffect(() => {
    if (sp != null && !writer.busy() && Date.now() - touched.current > 1500) setV({ percent: sp, muted: !!sm });
  }, [sp, sm, mode, writer]);
  const setPercent = (p: number) => {
    touched.current = Date.now();
    setV({ percent: p, muted: mode === "web" && p === 0 });
    writer.push(p);
  };
  const input = useRef<HTMLInputElement>(null);
  useWheelStep(input, (d) => { if (mode) setPercent(clamp(v.percent + d)); }, 5);
  const toggle = () => {
    if (mode === "local") {
      touched.current = Date.now();
      setV({ ...v, muted: !v.muted });
      pcIpc.setApp("spotify", null, !v.muted).catch(() => setFail("other"));
    } else if (v.muted) setPercent(before.current || 50);
    else { before.current = v.percent; setPercent(0); }
  };
  const why = mode === "web" ? `Volume du lecteur Spotify (${device!.name})` : mode === "local" ? "Volume Windows de Spotify" : fail ? volumeNote(fail, false) : "Aucun appareil Spotify actif";
  const Icon = v.muted || v.percent === 0 ? VolumeX : v.percent < 50 ? Volume1 : Volume2;
  return (
    <div className="mu-vol" title={why}>
      <button type="button" disabled={!mode} aria-pressed={v.muted} aria-label={v.muted ? "Rétablir le son de Spotify" : "Couper le son de Spotify"} onClick={toggle}>
        <Icon size={16} />
      </button>
      <input ref={input} type="range" className="qc-vol" min={0} max={100} step={1} disabled={!mode} aria-label="Volume de Spotify" aria-description={why}
        aria-valuetext={v.muted ? "coupé" : `${v.percent} %`} value={v.percent} style={{ "--v": `${v.percent}%` } as CSSProperties}
        onChange={(e) => setPercent(Number(e.target.value))} />
    </div>
  );
}
