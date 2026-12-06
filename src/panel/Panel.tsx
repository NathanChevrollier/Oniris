import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { ipc, listen, onConfirm, onPanelState, toolIpc } from "../lib/ipc";
import { useSettings } from "../lib/settings";
import { usePanelStore } from "./store";
import { focusHeaderButton, Header } from "./Header";
import { Timeline, type TimelineItem } from "./Timeline";
import { useTopic } from "../lib/data";
import { AgendaCard } from "../modules/agenda/AgendaCard";
import { TimerCard } from "../modules/timers/TimerCard";
import { NotesCard } from "../modules/notes/NotesCard";
import { PcCard } from "../modules/system/PcCard";
import { ClipboardCard } from "../modules/clipboard/ClipboardCard";
import { ProjectsCard } from "../modules/projects/ProjectsCard";
import { FavoritesCard } from "../modules/favorites/FavoritesCard";
import { IrisReply } from "../modules/iris/IrisReply";
import { MailCard } from "../modules/mail/MailCard";
import { Ambient, MusicCard } from "../modules/music/MusicCard";
import { useNow } from "../lib/time";
import { agendaIpc, dayBounds, dayKey, type AgendaEvent } from "../modules/agenda/api";
import { remindersIpc, type Reminder } from "../modules/reminders/api";
import { JournalSheet } from "../modules/iris/JournalSheet";
import { SettingsSheet, type SettingsCat } from "../modules/settings/SettingsSheet";
import { AccountsSheet } from "../modules/accounts/AccountsSheet";
import { Welcome } from "../modules/onboarding/Welcome";
import { CardGrid } from "./CardGrid";
import { CommandPalette } from "./CommandPalette";
import { ConfirmQueue } from "./ConfirmQueue";
import { Handle } from "./Handle";
import { WindowDock } from "../modules/windows/WindowDock";
import { applyGlass, glassAlpha, setGlassMeasure, useGlassMeasure, useVoidClick, type GlassMeasure } from "./surface";
import "../ui/tokens.css";
import "../ui/glass.css";
import "../ui/motion.css";
import "./panel.css";

const NO_EVENTS: AgendaEvent[] = [];
const NO_REMINDERS: Reminder[] = [];
const NO_COLORS: string[] = [];
const COMPACT_MAIL = ["mails"];

export function Panel() {
  const open = usePanelStore((s) => s.open);
  const [accountsOpen, setAccountsOpen] = useState(false);
  const openAccounts = useCallback(() => setAccountsOpen(true), []);
  const closeAccounts = useCallback(() => {
    setAccountsOpen(false);
    focusHeaderButton("accounts");
  }, []);
  const [journalOpen, setJournalOpen] = useState(false);
  const openJournal = useCallback(() => setJournalOpen(true), []);
  const closeJournal = useCallback(() => { setJournalOpen(false); focusHeaderButton("journal"); }, []);
  // Réglages : null = fermés ; sinon la catégorie d'ouverture (« IRIS » et « Réparer » ouvrent celle d'IRIS).
  const [settingsAt, setSettingsAt] = useState<SettingsCat | null>(null);
  const openSettings = useCallback(() => setSettingsAt("general"), []);
  const openIris = useCallback(() => setSettingsAt("iris"), []);
  const closeSettings = useCallback(() => { focusHeaderButton(settingsAt === "iris" ? "iris" : "settings"); setSettingsAt(null); }, [settingsAt]);
  const goTo = useCallback((sheet: "iris" | "voice" | "accounts") => { setSettingsAt(sheet === "accounts" ? null : sheet); if (sheet === "accounts") setAccountsOpen(true); }, []);
  const settingsToAccounts = useCallback(() => goTo("accounts"), [goTo]);
  // Une confirmation arrive : la feuille ouverte se ferme, sinon la carte resterait inerte dessous.
  const pendingCount = usePanelStore((s) => s.pending.length);
  useEffect(() => {
    if (pendingCount === 0) return;
    setAccountsOpen(false); setJournalOpen(false); setSettingsAt(null);
    // Le focus était dans la feuille (ou sur la carte, alors inerte) : on le rend à « Refuser », jamais à « Autoriser ».
    const t = setTimeout(() => document.querySelector<HTMLElement>("[data-confirm-refuse]")?.focus(), 0);
    return () => clearTimeout(t);
  }, [pendingCount]);
  const [welcome, setWelcome] = useState(false);
  const [colors, setColors] = useState<string[]>(NO_COLORS);
  // Mails sans compte : la tuile se réduit et laisse la place aux voisines.
  const [mailEmpty, setMailEmpty] = useState(false);
  const settings = useSettings();
  const now = useNow(60_000, open);
  // La clé du jour recharge la frise après minuit (ou à la réouverture le lendemain).
  const today = useTopic<AgendaEvent[]>("agenda", () => agendaIpc.between(...dayBounds(new Date())), NO_EVENTS, dayKey(now));
  // Les événements « journée entière » n'ont pas d'heure : ils restent dans la carte Agenda.
  const items = useMemo<TimelineItem[]>(() => today.data.filter((e) => !e.all_day).map((e) => ({
    start: new Date(e.start_ms), end: e.end_ms == null ? undefined : new Date(e.end_ms), label: e.title, kind: "event", color: e.color ?? undefined, readonly: e.readonly,
  })), [today.data]);

  const reminders = useTopic<Reminder[]>("reminders", remindersIpc.list, NO_REMINDERS, dayKey(now));
  const dots = useMemo<TimelineItem[]>(() => {
    const [from, to] = dayBounds(now);
    return reminders.data.filter((r) => !r.done && r.due_ms != null && r.due_ms >= from && r.due_ms < to)
      .map((r) => ({ start: new Date(r.due_ms!), label: r.text, kind: "reminder" as const }));
  }, [reminders.data, now]);

  useEffect(() => {
    const un = onPanelState((p) => usePanelStore.getState().setOpen(p.open));
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") ipc.panelClose(); };
    window.addEventListener("keydown", esc);
    return () => { un.then((f) => f()); window.removeEventListener("keydown", esc); };
  }, []);
  // Fermé : remontée animée, animations en pause (panel.css) et `rise` réarmée pour la prochaine ouverture.
  // Rouvert : le panneau repart de sa place même s'il avait été « tiré » vers le haut par la poignée.
  const panel = useRef<HTMLElement>(null);
  useEffect(() => { document.body.classList.toggle("closed", !open); if (open) panel.current?.style.removeProperty("--pull"); }, [open]);
  // Verre automatique : fond mesuré par Rust à l'ouverture puis en continu, panneau ouvert.
  const measured = useGlassMeasure();
  useEffect(() => { const un = listen<GlassMeasure>("oniris://glass", (e) => setGlassMeasure(e.payload)); return () => { un.then((f) => f()); }; }, []);
  useEffect(() => applyGlass(glassAlpha(settings.glass_mode, settings.glass_opacity, measured, settings.glass_app_boost)),
    [settings.glass_mode, settings.glass_opacity, settings.glass_app_boost, measured]);
  const scrim = useVoidClick(() => { if (!usePanelStore.getState().pinned) void ipc.panelClose(); });
  const pct = settings.panel_height_pct;
  const covered = welcome || accountsOpen || journalOpen || settingsAt !== null;

  return (
    <>
      <div className="scrim" data-void {...scrim} />
      <section ref={panel} className="panel" aria-label="Oniris" data-sized={pct ? "" : undefined} style={pct ? { "--panel-pct": pct } as CSSProperties : undefined}>
        <Ambient colors={colors} />
        <div className="inner" inert={covered}>
          <Header name={settings.user_name} onAccounts={openAccounts} onIris={openIris} onJournal={openJournal} onSettings={openSettings} />
          <IrisReply showBriefing={settings.show_briefing} />
          {/* « timeline » : frise et fenêtres partagent une ligne, le dock ne prend que la largeur de ses icônes. */}
          <div className="strip">
            <Timeline startHour={settings.timeline_start_hour} endHour={settings.timeline_end_hour} items={[...items, ...dots]} />
            {settings.dock_position === "timeline" && <WindowDock />}
          </div>
          {settings.dock_position === "row" && <WindowDock />}
          <ConfirmQueue subscribe={onConfirm} resolve={toolIpc.resolve} />
          <CardGrid hidden={settings.hidden_cards} compact={mailEmpty ? COMPACT_MAIL : undefined} slots={{ music: <MusicCard onAccounts={openAccounts} onColors={setColors} />, mails: <MailCard onAccounts={openAccounts} onEmpty={setMailEmpty} />, agenda: <AgendaCard />, projects: <ProjectsCard />, notes: <NotesCard />, clipboard: <ClipboardCard />, vps: <FavoritesCard />, pc: <PcCard />, timer: <TimerCard /> }} />
          <CommandPalette />
          {settings.dock_position === "search" && <WindowDock />}
        </div>
        <Handle pct={pct} panel={panel} inert={covered} />
        <Welcome covered={accountsOpen || settingsAt !== null} onActive={setWelcome} onGo={goTo} />
        <AccountsSheet open={accountsOpen} onClose={closeAccounts} onAutoOpen={openAccounts} />
        <JournalSheet open={journalOpen} onClose={closeJournal} />
        <SettingsSheet open={settingsAt !== null} section={settingsAt ?? "general"} onClose={closeSettings} onAccounts={settingsToAccounts} />
      </section>
    </>
  );
}
