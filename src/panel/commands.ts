/**
 * Commandes directes de la barre, sans passer par IRIS : « vol 30 », « mute », « bt off », « veille »,
 * « vscode → gauche », « spotify écran 2 »… Parseur pur : l'exécution (appels Tauri) est dans CommandPalette.
 */
export type PowerKind = "lock" | "sleep" | "restart" | "shutdown";
export type Action =
  | { t: "volume"; percent: number }
  | { t: "mute"; muted: boolean }
  | { t: "bluetooth"; on: boolean }
  | { t: "wifi"; on: boolean }
  | { t: "power"; action: PowerKind }
  | { t: "taskmgr" }
  | { t: "move"; app: string; screen: string };

export type Direct = {
  action: Action;
  title: string;
  subtitle: string;
  /** Présent : une première Entrée arme, la seconde exécute. */
  confirm?: string;
  /** Message affiché une fois fait. */
  done: string;
};

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/['’]/g, " ").replace(/\s+/g, " ").trim();
const ENTER = "Entrée pour exécuter";

const POWER: Record<string, { action: PowerKind; label: string; confirm?: string; done: string }> = {
  veille: { action: "sleep", label: "Mettre le PC en veille", confirm: "Entrée de nouveau pour confirmer la veille", done: "Mise en veille…" },
  "mettre en veille": { action: "sleep", label: "Mettre le PC en veille", confirm: "Entrée de nouveau pour confirmer la veille", done: "Mise en veille…" },
  sleep: { action: "sleep", label: "Mettre le PC en veille", confirm: "Entrée de nouveau pour confirmer la veille", done: "Mise en veille…" },
  verrouiller: { action: "lock", label: "Verrouiller la session", done: "Session verrouillée" },
  lock: { action: "lock", label: "Verrouiller la session", done: "Session verrouillée" },
  redemarrer: { action: "restart", label: "Redémarrer le PC", confirm: "Entrée de nouveau pour confirmer le redémarrage", done: "Redémarrage…" },
  restart: { action: "restart", label: "Redémarrer le PC", confirm: "Entrée de nouveau pour confirmer le redémarrage", done: "Redémarrage…" },
  eteindre: { action: "shutdown", label: "Éteindre le PC", confirm: "Entrée de nouveau pour confirmer l'extinction", done: "Extinction…" },
  shutdown: { action: "shutdown", label: "Éteindre le PC", confirm: "Entrée de nouveau pour confirmer l'extinction", done: "Extinction…" },
};

const ON = new Set(["on", "oui", "active", "activer", "allume"]);
const OFF = new Set(["off", "non", "desactive", "desactiver", "eteint"]);

/** Écrans nommés (la fenêtre de l'appli va sur cet écran, maximisée) ; un numéro compte de gauche à droite. */
const SCREEN_NAME: Record<string, string> = { gauche: "l'écran de gauche", droite: "l'écran de droite", principal: "l'écran principal", secondaire: "l'écran secondaire" };
const MARK = String.raw`(?:\s*(?:→|->|>)\s*|\s+(?:à|a|sur|vers)\s+)`;
// Mot d'écran sans « écran » : il faut une flèche ou une préposition, sinon « sortie gauche » serait pris pour une commande.
const MOVE_NAMED = new RegExp(String.raw`^(.+?)${MARK}(?:l['’]?\s*[ée]cran\s+)?(gauche|droite|principal|secondaire)$`, "iu");
const MOVE_SCREEN = new RegExp(String.raw`^(.+?)(?:${MARK}|\s+)(?:l['’]\s*)?[ée]cran\s+(\d|gauche|droite|principal|secondaire)$`, "iu");

export function parseCommand(text: string): Direct | null {
  const raw = text.trim();
  const s = fold(raw);
  if (!s) return null;

  let m = /^(?:vol|volume|son)(?: a)? (\d{1,3}) ?%?$/.exec(s);
  if (m) {
    const percent = Math.min(+m[1], 100);
    return { action: { t: "volume", percent }, title: `Régler le volume à ${percent} %`, subtitle: ENTER, done: `Volume à ${percent} %` };
  }
  if (s === "mute" || s === "muet" || s === "couper le son") return { action: { t: "mute", muted: true }, title: "Couper le son", subtitle: ENTER, done: "Son coupé" };
  if (s === "unmute" || s === "demute" || s === "remettre le son") return { action: { t: "mute", muted: false }, title: "Rétablir le son", subtitle: ENTER, done: "Son rétabli" };

  m = /^(bt|bluetooth|wi-?fi) (\w+)$/.exec(s);
  if (m && (ON.has(m[2]) || OFF.has(m[2]))) {
    const on = ON.has(m[2]);
    const wifi = m[1].startsWith("wi");
    const name = wifi ? "Wi-Fi" : "Bluetooth";
    return { action: { t: wifi ? "wifi" : "bluetooth", on }, title: `${on ? "Activer" : "Désactiver"} le ${name}`, subtitle: ENTER, done: `${name} ${on ? "activé" : "désactivé"}` };
  }

  const p = POWER[s];
  if (p) return { action: { t: "power", action: p.action }, title: p.label, subtitle: p.confirm ? "Entrée, puis Entrée de nouveau pour confirmer" : ENTER, confirm: p.confirm, done: p.done };
  if (/^(?:gestionnaire(?: des taches)?|task ?manager|taskmgr)$/.test(s)) return { action: { t: "taskmgr" }, title: "Ouvrir le Gestionnaire des tâches", subtitle: ENTER, done: "Gestionnaire des tâches ouvert" };

  m = MOVE_SCREEN.exec(raw) ?? MOVE_NAMED.exec(raw);
  if (m && m[1].trim().length <= 40) {
    const app = m[1].trim();
    const screen = fold(m[2]);
    if (screen === "0") return null;
    const where = SCREEN_NAME[screen] ?? `l'écran ${screen}`;
    return { action: { t: "move", app, screen }, title: `Déplacer ${app} sur ${where}`, subtitle: ENTER, done: `${app} déplacé sur ${where}` };
  }
  return null;
}
