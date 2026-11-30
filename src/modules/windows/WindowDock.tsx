import { useCallback, useEffect, useRef, useState, type MouseEvent } from "react";
import { AppWindow, Check, LayoutGrid, Pencil, Play, Trash2, X } from "lucide-react";
import { usePanelStore } from "../../panel/store";
import { useAppIcon, windowsIpc, workspacesIpc, type AppGroup, type GroupWin, type Workspace } from "./api";
import "./windows.css";

/** Relevé léger tant que le panneau est ouvert (rien en tâche de fond une fois fermé). */
const POLL_MS = 1500;
const NO_GROUPS: AppGroup[] = [];

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Fenêtres ouvertes, regroupées par application, relevées tant que le panneau est ouvert. */
export function useOpenWindows(): AppGroup[] {
  const open = usePanelStore((s) => s.open);
  const [groups, setGroups] = useState<AppGroup[]>(NO_GROUPS);
  const last = useRef("");
  const refresh = useCallback(() => windowsIpc.list().then((g) => {
    const json = JSON.stringify(g);
    if (json !== last.current) { last.current = json; setGroups(g); }
  }, () => {}), []);
  useEffect(() => {
    if (!open) return;
    void refresh();
    const t = setInterval(() => { if (!document.hidden) void refresh(); }, POLL_MS);
    return () => clearInterval(t);
  }, [open, refresh]);
  return groups;
}

/** Clic du milieu : ferme (le défilement automatique du navigateur est coupé dès l'appui). */
const middle = (onClose: () => void) => ({
  onMouseDown: (e: MouseEvent) => { if (e.button === 1) e.preventDefault(); },
  onAuxClick: (e: MouseEvent) => { if (e.button === 1) { e.preventDefault(); onClose(); } },
});

function Icon({ k }: { k: string }) {
  const src = useAppIcon(k);
  return src ? <img src={src} alt="" width={22} height={22} /> : <AppWindow size={17} aria-hidden />;
}

function AppButton({ group }: { group: AppGroup }) {
  const [menu, setMenu] = useState(false);
  const { windows: ws } = group;
  const active = ws.some((w) => w.foreground);
  const first = ws[0];
  const fire = (p: Promise<void>) => void p.catch((e) => console.warn("[oniris] fenêtre", message(e)));
  const title = ws.length === 1 ? first.title : `${group.name} · ${ws.length} fenêtres`;
  // Plusieurs fenêtres : le menu en liste les titres ; fermé dès qu'il perd le focus ou sur Échap.
  return (
    <span className="wd-item" onBlur={(e) => { if (menu && !e.currentTarget.contains(e.relatedTarget as Node | null)) setMenu(false); }}
      onKeyDown={(e) => { if (menu && e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setMenu(false); } }}>
      <button type="button" className={`wd-app${active ? " on" : ""}${ws.every((w) => w.state === "min") ? " min" : ""}`} title={title} aria-label={title}
        aria-haspopup={ws.length > 1 ? "menu" : undefined} aria-expanded={ws.length > 1 ? menu : undefined}
        onClick={() => (ws.length > 1 ? setMenu(!menu) : fire(windowsIpc.focus(first.id)))}
        {...middle(() => { if (ws.length === 1) fire(windowsIpc.close(first.id)); })}>
        <Icon k={group.key} />
        {ws.length > 1 && <b>{ws.length}</b>}
      </button>
      {menu && (
        <div className="wd-menu" role="menu" aria-label={group.name}>
          {ws.map((w) => <WinRow key={w.id} w={w} onPick={() => { setMenu(false); fire(windowsIpc.focus(w.id)); }} onClose={() => fire(windowsIpc.close(w.id))} />)}
        </div>
      )}
    </span>
  );
}

function WinRow({ w, onPick, onClose }: { w: GroupWin; onPick: () => void; onClose: () => void }) {
  return (
    <div className={`wd-row${w.foreground ? " on" : ""}`} role="none">
      <button type="button" role="menuitem" title={w.title} onClick={onPick} {...middle(onClose)}>{w.title}{w.state === "min" && <small>réduite</small>}</button>
      <button type="button" className="wd-x" aria-label={`Fermer ${w.title}`} title="Fermer" onClick={onClose}><X size={12} /></button>
    </div>
  );
}

/** Espaces de travail : enregistrer la disposition actuelle, restaurer, renommer, supprimer. */
function Workspaces() {
  const [menu, setMenu] = useState(false);
  const [list, setList] = useState<Workspace[]>([]);
  const [name, setName] = useState("");
  const [note, setNote] = useState("");
  const [edit, setEdit] = useState<{ id: number; name: string } | null>(null);
  const [sure, setSure] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const reload = useCallback(() => workspacesIpc.list().then(setList, () => {}), []);
  useEffect(() => { if (menu) { void reload(); input.current?.focus(); } else { setEdit(null); setSure(null); setNote(""); } }, [menu, reload]);
  // Une action à la fois : enregistrer ou restaurer prend plusieurs secondes (applications à lancer).
  const run = async (what: () => Promise<unknown>, ok?: (r: unknown) => string) => {
    if (busy) return;
    setBusy(true);
    try { const r = await what(); setNote(ok ? ok(r) : ""); await reload(); } catch (e) { setNote(message(e)); } finally { setBusy(false); }
  };
  const save = () => { const n = name.trim(); if (n) void run(() => workspacesIpc.save(n).then(() => setName("")), () => `« ${n} » enregistré`); };
  return (
    <span className="wd-item wd-ws"
      onBlur={(e) => { if (menu && !busy && !e.currentTarget.contains(e.relatedTarget as Node | null)) setMenu(false); }}
      onKeyDown={(e) => { if (menu && e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setMenu(false); } }}>
      <button type="button" className={`wd-btn${menu ? " on" : ""}`} aria-haspopup="dialog" aria-expanded={menu} title="Espaces de travail" onClick={() => setMenu(!menu)}>
        <LayoutGrid size={14} aria-hidden /><span>Espaces</span>
      </button>
      {menu && (
        <div className="wd-menu wd-wide" role="dialog" aria-label="Espaces de travail">
          {list.length === 0 && <p className="wd-empty">Aucun espace. Dispose tes fenêtres, puis enregistre-les sous un nom.</p>}
          {list.map((w) => edit?.id === w.id ? (
            <form key={w.id} className="wd-edit" onSubmit={(e) => { e.preventDefault(); void run(() => workspacesIpc.rename(w.id, edit.name).then(() => setEdit(null))); }}>
              <input aria-label="Nouveau nom" value={edit.name} maxLength={40} autoFocus onChange={(e) => setEdit({ id: w.id, name: e.target.value })} />
              <button type="submit" className="wd-x" aria-label="Valider le nom"><Check size={13} /></button>
              <button type="button" className="wd-x" aria-label="Annuler" onClick={() => setEdit(null)}><X size={13} /></button>
            </form>
          ) : (
            <div key={w.id} className="wd-row">
              <button type="button" className="wd-go" title={w.apps.join(", ")} disabled={busy}
                onClick={() => void run(() => workspacesIpc.restore(w.name), (r) => (r as { message?: string })?.message ?? `« ${w.name} » restauré`)}>
                <Play size={11} aria-hidden /><span>{w.name}</span><small>{w.windows} fenêtre{w.windows > 1 ? "s" : ""}</small>
              </button>
              <button type="button" className="wd-x" aria-label={`Renommer ${w.name}`} title="Renommer" onClick={() => setEdit({ id: w.id, name: w.name })}><Pencil size={12} /></button>
              {sure === w.id
                ? <button type="button" className="wd-x wd-danger" aria-label={`Confirmer la suppression de ${w.name}`} onClick={() => { setSure(null); void run(() => workspacesIpc.remove(w.id)); }}>Supprimer ?</button>
                : <button type="button" className="wd-x" aria-label={`Supprimer ${w.name}`} title="Supprimer" onClick={() => setSure(w.id)}><Trash2 size={12} /></button>}
            </div>
          ))}
          <form className="wd-save" onSubmit={(e) => { e.preventDefault(); save(); }}>
            <input ref={input} aria-label="Nom du nouvel espace" placeholder="Enregistrer la disposition actuelle…" value={name} maxLength={40} onChange={(e) => setName(e.target.value)} />
            <button type="submit" disabled={busy || !name.trim()}>Enregistrer</button>
          </form>
          <p className="wd-note" role="status" aria-live="polite">{busy ? "En cours…" : note}</p>
        </div>
      )}
    </span>
  );
}

export function WindowDock() {
  const groups = useOpenWindows();
  return (
    <nav className="wd" aria-label="Fenêtres ouvertes">
      <div className="wd-apps">
        {groups.map((g) => <AppButton key={g.key} group={g} />)}
        {groups.length === 0 && <span className="wd-none">Aucune fenêtre ouverte</span>}
      </div>
      <Workspaces />
    </nav>
  );
}
