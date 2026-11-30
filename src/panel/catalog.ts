/**
 * Catalogue de ce que sait faire la barre (fonctions de calcul, commandes directes, aide-mémoire `?`) :
 * source unique des suggestions, du rappel de syntaxe et de l'aide. Un test vérifie que chaque exemple est
 * bien évalué par calc.ts / commands.ts (pas de dérive).
 */
export type Fn = { name: string; aliases: string[]; args: string; sig: string; desc: string; ex: string };
export const FUNCTIONS: Fn[] = [
  { name: "sqrt", aliases: ["racine"], args: "nombre", sig: "sqrt(x)", desc: "racine carrée", ex: "sqrt(144)" },
  { name: "abs", aliases: [], args: "nombre", sig: "abs(x)", desc: "valeur absolue", ex: "abs(-5)" },
  { name: "round", aliases: ["arrondi"], args: "nombre; décimales", sig: "round(x; n)", desc: "arrondi à n décimales", ex: "round(3,14159; 2)" },
  { name: "min", aliases: [], args: "nombres séparés par ;", sig: "min(a; b; …)", desc: "le plus petit", ex: "min(4; 9; 2)" },
  { name: "max", aliases: [], args: "nombres séparés par ;", sig: "max(a; b; …)", desc: "le plus grand", ex: "max(4; 9; 2)" },
  { name: "somme", aliases: ["sum"], args: "nombres séparés par ;", sig: "somme(a; b; …)", desc: "somme d'une liste", ex: "somme(12; 15; 9)" },
  { name: "moyenne", aliases: ["moy", "mean", "avg"], args: "nombres séparés par ;", sig: "moyenne(a; b; …)", desc: "moyenne d'une liste", ex: "moyenne(12; 15; 9)" },
  { name: "mediane", aliases: ["médiane", "median"], args: "nombres séparés par ;", sig: "mediane(a; b; …)", desc: "médiane d'une liste", ex: "mediane(12; 15; 9)" },
  { name: "Q1", aliases: [], args: "nombres séparés par ;", sig: "Q1(a; b; …)", desc: "premier quartile", ex: "Q1(1; 2; 3; 4; 5)" },
  { name: "Q3", aliases: [], args: "nombres séparés par ;", sig: "Q3(a; b; …)", desc: "troisième quartile", ex: "Q3(1; 2; 3; 4; 5)" },
  { name: "ecartype", aliases: ["écartype", "Sx"], args: "au moins 2 nombres séparés par ;", sig: "ecartype(a; b; …)", desc: "écart-type d'échantillon", ex: "ecartype(2; 4; 4; 5)" },
  { name: "sigma", aliases: ["σ"], args: "nombres séparés par ;", sig: "sigma(a; b; …)", desc: "écart-type de population", ex: "sigma(2; 4; 4; 5)" },
];

/** Commande directe : `key` est le premier mot de `ex` (le test le vérifie avec parseCommand). */
export type Dir = { key: string; aliases: string[]; sig: string; desc: string; ex: string; arg: boolean };
export const DIRECT: Dir[] = [
  { key: "vol", aliases: ["volume", "son"], sig: "vol 30", desc: "régler le volume", ex: "vol 30", arg: true },
  { key: "mute", aliases: ["muet"], sig: "mute", desc: "couper le son", ex: "mute", arg: false },
  { key: "unmute", aliases: ["demute"], sig: "unmute", desc: "rétablir le son", ex: "unmute", arg: false },
  { key: "bt", aliases: ["bluetooth"], sig: "bt on | off", desc: "activer ou couper le Bluetooth", ex: "bt off", arg: true },
  { key: "wifi", aliases: [], sig: "wifi on | off", desc: "activer ou couper le Wi-Fi", ex: "wifi on", arg: true },
  { key: "veille", aliases: [], sig: "veille", desc: "mettre le PC en veille", ex: "veille", arg: false },
  { key: "verrouiller", aliases: [], sig: "verrouiller", desc: "verrouiller la session", ex: "verrouiller", arg: false },
  { key: "redemarrer", aliases: [], sig: "redemarrer", desc: "redémarrer le PC", ex: "redemarrer", arg: false },
  { key: "eteindre", aliases: [], sig: "eteindre", desc: "éteindre le PC", ex: "eteindre", arg: false },
  { key: "gestionnaire", aliases: [], sig: "gestionnaire", desc: "ouvrir le Gestionnaire des tâches", ex: "gestionnaire", arg: false },
];

export const SCREENS = ["gauche", "droite", "principal", "secondaire", "écran 2", "écran 3"];

export type HelpItem = { text: string; desc: string; ex?: string; check?: "calc" | "cmd" };
export const HELP: { title: string; items: HelpItem[] }[] = [
  { title: "Calculs & fonctions", items: [
    { text: "15% de 240", desc: "pourcentage", ex: "15% de 240", check: "calc" },
    { text: "2^10 · √144", desc: "puissance, racine", ex: "2^10", check: "calc" },
    ...FUNCTIONS.filter((f) => ["moyenne", "mediane", "ecartype", "round"].includes(f.name)).map((f) => ({ text: f.sig, desc: f.desc, ex: f.ex, check: "calc" as const })),
    { text: "… et sqrt, abs, min, max, somme, Q1, Q3, sigma", desc: "séparer par ;" },
  ] },
  { title: "Unités & conversions", items: [
    { text: "5 km en mi", desc: "longueurs, poids, températures, octets…", ex: "5 km en mi", check: "calc" },
    { text: "100 °F en °C", desc: "températures", ex: "100 °F en °C", check: "calc" },
    { text: "30 € en $", desc: "devises (taux BCE)", ex: "30 € en $" },
  ] },
  { title: "Durées & heures", items: [
    { text: "2h30 + 45 min", desc: "durées", ex: "2h30 + 45 min", check: "calc" },
    { text: "18:45 + 2h", desc: "heures", ex: "18:45 + 2h", check: "calc" },
  ] },
  { title: "Grands nombres (jeux)", items: [
    { text: "2k × 3", desc: "suffixes k, M, Md", ex: "2k × 3", check: "calc" },
    { text: "10 Sx + 1 Sp", desc: "K M B T Qa Qi Sx Sp Oc No Dc … Ce", ex: "10sx + 1Sp", check: "calc" },
  ] },
  { title: "Commandes directes", items: [
    ...DIRECT.map((d) => ({ text: d.sig, desc: d.desc, ex: d.ex, check: "cmd" as const })),
    { text: "spotify → gauche", desc: "déplacer une appli (droite, principal, écran 2…)", ex: "spotify → gauche", check: "cmd" },
  ] },
  { title: "Commandes /", items: [
    { text: "/minuteur 10 min", desc: "lancer un minuteur", ex: "/minuteur 10 min" },
    { text: "/note idée", desc: "noter quelque chose", ex: "/note " },
    { text: "/rappel …", desc: "créer un rappel", ex: "/rappel " },
    { text: "/événement …", desc: "ajouter à l'agenda", ex: "/événement " },
    { text: "/météo Lyon", desc: "changer la ville", ex: "/météo " },
    { text: "/focus", desc: "session focus", ex: "/focus" },
    { text: "/presse-papiers", desc: "historique du presse-papiers", ex: "/presse-papiers" },
  ] },
  { title: "Raccourcis clavier", items: [
    { text: "Entrée", desc: "ouvrir / exécuter la ligne choisie" },
    { text: "Ctrl+Entrée", desc: "dossier parent, ou reprendre un projet" },
    { text: "Ctrl+Maj+Entrée", desc: "demander à Claude" },
    { text: "Tab", desc: "compléter la suggestion (Alt+↑↓ pour changer)" },
    { text: "Ctrl+Espace", desc: "aperçu du fichier" },
    { text: "=", desc: "historique des calculs", ex: "=" },
    { text: "Ctrl+1…7", desc: "filtres par type (Ctrl+0 : aucun)" },
    { text: "Échap", desc: "vider la barre, puis fermer" },
  ] },
];

export type Sugg = { key: string; label: string; desc: string; from: number; insert: string; back: number };
export type Hints = { items: Sugg[]; reminder: string | null };

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
const FN_BY_NAME = new Map(FUNCTIONS.flatMap((f) => [f.name, ...f.aliases].map((n) => [fold(n), f] as const)));
const MOVE = /^(.{1,40}?)(?:\s*(?:→|->)\s*|\s+(?:à|sur|vers)\s+)(\p{L}*)$/u;

/** Applique une suggestion : nouveau texte et position du curseur. */
export function applySugg(text: string, caret: number, s: Sugg): { text: string; caret: number } {
  const next = text.slice(0, s.from) + s.insert + text.slice(caret);
  return { text: next, caret: s.from + s.insert.length - s.back };
}

/** Suggestions (fonctions, commandes directes, destinations) et rappel de syntaxe pour `text` avec le curseur en `caret`. */
export function suggest(text: string, caret = text.length): Hints {
  const head = text.slice(0, caret);
  const tail = text.slice(caret);
  const items: Sugg[] = [];

  // Destination après « appli → » / « à » / « sur » / « vers ».
  const mv = MOVE.exec(head);
  if (mv && !tail) {
    const w = fold(mv[2]);
    for (const s of SCREENS) if (fold(s).startsWith(w) && fold(s) !== w) items.push({ key: s, label: s, desc: `déplacer ${mv[1].trim()}`, from: caret - mv[2].length, insert: s, back: 0 });
    if (items.length) return { items, reminder: null };
  }

  // Dernier mot (≥ 2 lettres), pas collé à un nombre (« 10 min » est une durée) ni coupé par la suite d'un mot.
  const wm = /(?<![\p{L}\p{N}])(\p{L}{2,})$/u.exec(head);
  if (wm && !/^\p{L}/u.test(tail) && !/\d\s*$/.test(head.slice(0, wm.index))) {
    const w = fold(wm[1]);
    const from = wm.index;
    const hit = (names: string[]) => names.find((n) => fold(n).startsWith(w));
    if (!head.slice(0, from).trim() && !tail.trim()) {
      for (const d of DIRECT) {
        const n = hit([d.key, ...d.aliases]);
        if (n && !(fold(n) === w && !d.arg)) items.push({ key: d.key, label: d.sig, desc: d.desc, from, insert: `${n} `, back: 0 });
      }
    }
    // Mot seul dans la barre : 3 lettres, pour ne pas polluer la recherche d'applis (« mi » → Minecraft).
    const alone = !head.slice(0, from).trim();
    for (const f of alone && w.length < 3 ? [] : FUNCTIONS) {
      const n = hit([f.name, ...f.aliases]);
      if (n) items.push({ key: f.name, label: f.sig, desc: f.desc, from, insert: tail.startsWith("(") ? n : `${n}()`, back: tail.startsWith("(") ? 0 : 1 });
    }
  }

  // Rappel : curseur dans un appel de fonction non fermé.
  let reminder: string | null = null;
  const open: number[] = [];
  for (let i = 0; i < head.length; i++) { if (head[i] === "(") open.push(i); else if (head[i] === ")") open.pop(); }
  const o = open.pop();
  if (o !== undefined) {
    const nm = /([\p{L}\p{N}]+)\s*$/u.exec(head.slice(0, o));
    const f = nm && FN_BY_NAME.get(fold(nm[1]));
    if (f && nm) reminder = `${nm[1]}(${f.args}) — ex. ${f.ex}`;
  }
  return { items: items.slice(0, 4), reminder };
}
