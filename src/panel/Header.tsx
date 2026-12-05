import { useEffect, useRef, useState } from "react";
import { BookText, Moon, Pin, Settings, Sparkles, UserRound } from "lucide-react";
import { IrisOrb, IrisStatusLine } from "../modules/iris/IrisReply";
import { setVoicePaused, useVoice, useVoicePaused, voiceIpc } from "../modules/voice/api";
import { ipc } from "../lib/ipc";
import { useSettings } from "../lib/settings";
import { formatLongDate, greeting, hhmm, ss, useNow } from "../lib/time";
import { usePanelStore } from "./store";
import { WeatherBadge } from "../modules/weather/WeatherBadge";
import { QuickControls } from "./QuickControls";

/** Horloge isolée : seul composant rafraîchi chaque seconde, et seulement panneau ouvert. */
function Clock() {
  const open = usePanelStore((s) => s.open);
  const now = useNow(1000, open);
  return (
    <div className="t">{hhmm(now)}<span>:{ss(now)}</span></div>
  );
}

/**
 * Punaise « Garder ouvert » (session) : ni perte de focus ni clic à côté ne ferment le panneau.
 * Clic droit (ou touche Menu) : petit menu avec aussi « Rester ouvert sur les autres écrans » (réglage enregistré).
 */
export function PinButton() {
  const pinned = usePanelStore((s) => s.pinned);
  const otherScreen = !useSettings().panel_close_other_screen; // « rester ouvert » = ne pas se replier
  const [menu, setMenu] = useState(false);
  const first = useRef<HTMLButtonElement>(null);
  const btn = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (menu) first.current?.focus(); }, [menu]);
  const pin = (on: boolean) => { usePanelStore.getState().setPinned(on); void ipc.panelPin(on).catch(() => usePanelStore.getState().setPinned(!on)); };
  const toggleOtherScreen = () => void ipc.getSettings().then((s) => ipc.saveSettings({ ...s, panel_close_other_screen: !s.panel_close_other_screen })).catch(() => {});
  const close = (refocus: boolean) => { setMenu(false); if (refocus) btn.current?.focus(); };
  const label = pinned ? "Ne plus garder ouvert" : "Garder ouvert";
  return (
    <span className="pin-wrap"
      onBlur={(e) => { if (menu && !e.currentTarget.contains(e.relatedTarget as Node | null)) setMenu(false); }}
      onKeyDown={(e) => { if (menu && e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(true); } }}>
      <button ref={btn} type="button" className={`hdr-btn hdr-icon${pinned ? " on" : ""}`} aria-pressed={pinned} aria-label={label}
        aria-haspopup="menu" title={`${label} · clic droit : options`} onClick={() => pin(!pinned)}
        onContextMenu={(e) => { e.preventDefault(); setMenu(true); }}><Pin size={13} /></button>
      {menu && (
        <div className="pin-menu" role="menu" aria-label="Garder le panneau ouvert">
          <button ref={first} type="button" role="menuitemcheckbox" aria-checked={pinned} onClick={() => { pin(!pinned); close(true); }}>
            Garder ouvert<small>jusqu'au redémarrage</small></button>
          <button type="button" role="menuitemcheckbox" aria-checked={otherScreen} onClick={() => { toggleOtherScreen(); close(true); }}>
            Rester ouvert sur les autres écrans<small>quand la souris quitte l'écran</small></button>
        </div>
      )}
    </span>
  );
}

/** Veille d'IRIS : plus d'écoute du tout ; synchronisée avec le menu de l'icône. */
export function SleepButton() {
  const asleep = useVoicePaused();
  const label = asleep ? "Réveiller IRIS" : "Mettre IRIS en veille";
  return (
    <button type="button" className={`iris-sleep${asleep ? " on" : ""}`} aria-pressed={asleep} aria-label="IRIS en veille" title={label}
      onClick={() => void setVoicePaused(!asleep)}><Moon size={12} /></button>
  );
}

/** Rend le focus au bouton d'en-tête qui a ouvert la feuille (après le rendu où le fond redevient actif). */
export const focusHeaderButton = (sheet: string) => setTimeout(() => document.querySelector<HTMLElement>(`.hdr-btn[data-sheet="${sheet}"]`)?.focus(), 0);

export function Header({ name, onAccounts, onIris, onJournal, onSettings }: { name: string; onAccounts?: () => void; onIris?: () => void; onJournal?: () => void; onSettings?: () => void }) {
  const open = usePanelStore((s) => s.open);
  const talk = useVoice().phase === "listening" ? "Arrêter l'écoute" : "Parler à IRIS";
  const now = useNow(60_000, open);
  return (
    <header className="hdr">
      <div className="hello">
        <span>{formatLongDate(now)}</span>
        <h1>{greeting(now, name)}</h1>
        <nav className="hdr-actions" aria-label="Raccourcis">
          {onAccounts && <button type="button" className="hdr-btn" data-sheet="accounts" onClick={onAccounts}><UserRound size={13} />Comptes</button>}
          {onIris && <button type="button" className="hdr-btn" data-sheet="iris" onClick={onIris}><Sparkles size={13} />IRIS</button>}
          {onJournal && <button type="button" className="hdr-btn" data-sheet="journal" onClick={onJournal}><BookText size={13} />Journal</button>}
          {onSettings && <button type="button" className="hdr-btn" data-sheet="settings" onClick={onSettings}><Settings size={13} />Réglages</button>}
          <PinButton />
        </nav>
      </div>
      <div className="orb-wrap">
        <button type="button" className="orb-btn" aria-label={talk} title={talk} onClick={() => void voiceIpc.tap().catch(() => {})}><IrisOrb size={58} /></button>
        <div className="orb-line"><IrisStatusLine onFix={onIris} /><SleepButton /></div>
      </div>
      <div className="clock">
        <Clock />
        <WeatherBadge />
        <QuickControls />
      </div>
    </header>
  );
}
