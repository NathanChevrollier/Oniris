import { useEffect, useState } from "react";
import { invoke, isTauri } from "../../lib/ipc";

/** Miroirs de `oniris_core::workspaces` (`AppGroup`, `GroupWin`) et de `modules::taskbar::WorkspaceView`. */
export type WinState = "normal" | "max" | "min";
export type GroupWin = { id: number; title: string; state: WinState; foreground: boolean };
export type AppGroup = { key: string; name: string; windows: GroupWin[] };
export type Workspace = { id: number; name: string; windows: number; apps: string[] };
/** Compte rendu de `workspace.restore` (champs lus ici). */
export type RestoreReport = { message?: string };

export const windowsIpc = {
  list: (): Promise<AppGroup[]> => invoke("taskbar_list"),
  icon: (key: string): Promise<string | null> => invoke("taskbar_icon", { key }),
  focus: (id: number): Promise<void> => invoke("taskbar_focus", { id }),
  /** Demande de fermeture polie (`WM_CLOSE`) : l'application peut proposer d'enregistrer. */
  close: (id: number): Promise<void> => invoke("taskbar_close", { id }),
};

export const workspacesIpc = {
  list: (): Promise<Workspace[]> => invoke("workspaces_list"),
  save: (name: string): Promise<void> => invoke("workspaces_save", { name }),
  rename: (id: number, name: string): Promise<void> => invoke("workspaces_rename", { id, name }),
  remove: (id: number): Promise<void> => invoke("workspaces_delete", { id }),
  restore: (name: string): Promise<RestoreReport> => invoke("workspaces_restore", { name }),
};

/** Icônes déjà demandées : une requête par application pour toute la vie de la page. */
const icons = new Map<string, Promise<string | null>>();
const done = new Map<string, string | null>();

/** Icône d'une application de la liste (`null` tant qu'elle charge, ou si Windows n'en donne pas). */
export function useAppIcon(key: string): string | null {
  const [src, setSrc] = useState<string | null>(() => done.get(key) ?? null);
  useEffect(() => {
    if (!isTauri) return;
    let alive = true;
    let req = icons.get(key);
    if (!req) {
      req = windowsIpc.icon(key).catch(() => null).then((p) => { done.set(key, p); return p; });
      icons.set(key, req);
    }
    void req.then((p) => { if (alive) setSrc(p); });
    return () => { alive = false; };
  }, [key]);
  return src;
}
