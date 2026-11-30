/**
 * Calculs, durées, heures, unités et devises tapés dans la barre. Parseur maison à descente récursive :
 * jamais d'eval ni de Function ; nombres (« 1 000 000 », « 2,5k », « 1e6 »), + - × / ^ %, parenthèses,
 * « de » après un pourcentage, quelques fonctions sûres, durées « 2h30 », heures « 18:45 » et unités « 3 km ».
 */

/** Quantité : valeur en unité de base, entier exact (`b`) tant que possible, grandeur et unité d'affichage. */
type Q = { v: number; b?: bigint; dim: string | null; u: string | null; pct?: boolean };
type Tok = { t: "num"; q: Q; sci: boolean } | { t: "op"; v: string } | { t: "id"; v: string };

const OPS: Record<string, string> = { "**": "^", "×": "*", x: "*", X: "*", "÷": "/", ":": "/", ",": ";", "√": "sqrt", "π": "pi" };
const RE = new RegExp(
  "\\s*(?:" +
  "(\\d{1,2}):(\\d{2})(?![\\d:])" + // 1-2 heure « 18:45 »
  "|(\\d+)\\s*h\\s*(\\d{1,2})(?![\\d.,:])(?:\\s*min\\b)?" + // 3-4 durée « 2h30 »
  "|((?:\\d{1,3}(?:[ \\u00a0\\u202f]\\d{3})+(?!\\d)|\\d+)(?:[.,]\\d+)?|[.,]\\d+)(e[+-]?\\d+)?" + // 5-6 nombre « 1 000,5 », « 1e6 »
  "|(\\*\\*|[-+*/^%();,×x÷:√π])" + // 7 opérateur
  "|(q[13](?![a-z\\d])|[a-zà-öø-ÿµ°σ]+))", // 8 mot (« Q1 », « Q3 » : quartiles) : unité, suffixe, fonction, « de »
  "iy",
);

/** Découpe ; `null` dès qu'un caractère n'a rien à faire dans un calcul. */
function tokens(s: string): Tok[] | null {
  const out: Tok[] = [];
  let i = 0;
  while (i < s.length) {
    if (/^\s+$/.test(s.slice(i))) break;
    RE.lastIndex = i;
    const m = RE.exec(s);
    if (!m) return null;
    i = RE.lastIndex;
    if (m[1]) {
      if (+m[1] > 23 || +m[2] > 59) return null;
      out.push({ t: "num", q: { v: +m[1] * 3600 + +m[2] * 60, dim: "clock", u: null }, sci: false });
    } else if (m[3]) {
      if (+m[4] > 59) return null;
      out.push({ t: "num", q: { v: +m[3] * 3600 + +m[4] * 60, dim: "time", u: "h" }, sci: false });
    } else if (m[5]) {
      const lit = m[5].replace(/[   ]/g, "").replace(",", ".");
      const v = Number(lit + (m[6] ?? ""));
      const b = /^\d+$/.test(lit) && !m[6] ? BigInt(lit) : Number.isSafeInteger(v) ? BigInt(v) : undefined;
      out.push({ t: "num", q: { v, b, dim: null, u: null }, sci: !!m[6] });
    } else if (m[7] === "√" || m[7] === "π") out.push({ t: "id", v: OPS[m[7]] });
    else if (m[7]) out.push({ t: "op", v: OPS[m[7]] ?? m[7] });
    else out.push({ t: "id", v: m[8] });
  }
  return out;
}

/* Suffixes (casse respectée : « M » million, « m » mètre) et fonctions sûres. */
const SUFFIX: Record<string, number> = { k: 1e3, K: 1e3, M: 1e6, Md: 1e9, Mds: 1e9, md: 1e9, mds: 1e9, million: 1e6, millions: 1e6, milliard: 1e9, milliards: 1e9 };
/*
 * Grands nombres des jeux (échelle courte) : K, M, B, T, Qa, Qi, Sx, Sp, Oc, No, Dc, UDc… Vg, UVg… Ce.
 * Rang n → 10^(3n+3). Insensibles à la casse dès deux lettres (« 10sx + 1Sp ») ; B et T seuls en majuscule.
 */
const GAME_LABELS = ["K", "M", "B", "T", "Qa", "Qi", "Sx", "Sp", "Oc", "No"];
{
  const ones = ["", "U", "D", "T", "Qa", "Qi", "Sx", "Sp", "Oc", "No"];
  const tens = ["Dc", "Vg", "Tg", "Qag", "Qig", "Sxg", "Spg", "Ocg", "Nog"];
  for (const t of tens) for (const o of ones) GAME_LABELS.push(o + t);
  GAME_LABELS.push("Ce");
}
const GAME = new Map<string, number>(GAME_LABELS.map((l, n) => [l.length > 1 ? l.toLowerCase() : l, 3 * n + 3]));
GAME.set("qd", 15);
/** Exposant de 10 d'un suffixe de jeu, `undefined` sinon. */
const gameExp = (w: string) => GAME.get(w.length > 1 ? w.toLowerCase() : w);

const FUNCS: Record<string, [min: number, max: number, f: (...a: number[]) => number]> = {
  sqrt: [1, 1, Math.sqrt], racine: [1, 1, Math.sqrt], abs: [1, 1, Math.abs],
  round: [1, 2, (x, d = 0) => Math.round(x * 10 ** d) / 10 ** d], arrondi: [1, 2, (x, d = 0) => Math.round(x * 10 ** d) / 10 ** d],
  min: [1, 99, Math.min], max: [1, 99, Math.max],
  // Statistiques, arguments séparés par « ; » (la virgule reste le décimal). Quartiles : interpolation linéaire (Excel).
  somme: [1, 99, (...a) => sum(a)], sum: [1, 99, (...a) => sum(a)],
  moyenne: [1, 99, (...a) => mean(a)], moy: [1, 99, (...a) => mean(a)], mean: [1, 99, (...a) => mean(a)], avg: [1, 99, (...a) => mean(a)],
  mediane: [1, 99, (...a) => quantile(a, 0.5)], "médiane": [1, 99, (...a) => quantile(a, 0.5)], median: [1, 99, (...a) => quantile(a, 0.5)],
  q1: [1, 99, (...a) => quantile(a, 0.25)], q3: [1, 99, (...a) => quantile(a, 0.75)],
  // Écart-type d'échantillon (n-1) : « Sx » ; de population (n) : « σ ». « 10 Sx » reste le suffixe de jeu (10^21).
  sx: [2, 99, (...a) => deviation(a, 1)], ecartype: [2, 99, (...a) => deviation(a, 1)], "écartype": [2, 99, (...a) => deviation(a, 1)],
  sigma: [1, 99, (...a) => deviation(a, 0)], "σ": [1, 99, (...a) => deviation(a, 0)],
};
const sum = (a: number[]) => a.reduce((x, y) => x + y, 0);
const mean = (a: number[]) => sum(a) / a.length;
const deviation = (a: number[], ddof: number) => Math.sqrt(sum(a.map((x) => (x - mean(a)) ** 2)) / (a.length - ddof));
const quantile = (a: number[], p: number) => {
  const s = [...a].sort((x, y) => x - y);
  const i = (s.length - 1) * p;
  return s[Math.floor(i)] + (s[Math.ceil(i)] - s[Math.floor(i)]) * (i - Math.floor(i));
};
const own = <T,>(o: Record<string, T>, k: string): T | undefined => (Object.hasOwn(o, k) ? o[k] : undefined);
/** Unité connue : [grandeur, facteur] ; `hasOwn` écarte « constructor » et consorts. */
const unit = (name: string) => own(UNITS, name.toLowerCase());

const num = (v: number, b?: bigint): Q => ({ v, b, dim: null, u: null });
const fail = (): never => { throw new Error("calc"); };

function add(a: Q, b: Q, sign: 1 | -1): Q {
  if (b.pct) b = mul(a, b); // « 240 + 15 % » ajoute 15 % de 240
  const v = a.v + sign * b.v;
  const exact = a.b !== undefined && b.b !== undefined ? a.b + BigInt(sign) * b.b : undefined;
  if (a.dim === "clock" && b.dim === "time") return { v, dim: "clock", u: null };
  if (a.dim === "time" && b.dim === "clock" && sign === 1) return { v, dim: "clock", u: null };
  // Heure moins heure : durée, en passant minuit au besoin (« 1:00 - 23:00 » = 2 h).
  if (a.dim === "clock" && b.dim === "clock" && sign === -1) return { v: ((v % 86400) + 86400) % 86400, dim: "time", u: "h" };
  if (a.dim !== b.dim || a.dim === "clock") fail();
  return { v, b: exact, dim: a.dim, u: a.u ?? b.u };
}
function mul(a: Q, b: Q): Q {
  if ((a.dim && b.dim) || a.dim === "clock" || b.dim === "clock") fail();
  return { v: a.v * b.v, b: a.b !== undefined && b.b !== undefined ? a.b * b.b : undefined, dim: a.dim ?? b.dim, u: a.u ?? b.u };
}
function div(a: Q, b: Q): Q {
  const exact = a.b !== undefined && b.b !== undefined && b.b !== 0n && a.b % b.b === 0n ? a.b / b.b : undefined;
  if (!b.dim && a.dim !== "clock") return { v: a.v / b.v, b: exact, dim: a.dim, u: a.u };
  if (a.dim === b.dim && a.dim !== "clock") return num(a.v / b.v); // « 3 km / 500 m » = 6
  return fail();
}
function pow(a: Q, e: Q): Q {
  if (a.dim || e.dim) fail();
  // Entier exact seulement si le résultat reste raisonnable (≤ 1 000 chiffres).
  const exact = a.b !== undefined && e.b !== undefined && e.b >= 0n && Number(e.b) * Math.log10(Math.abs(a.v) || 1) <= 1000 ? a.b ** e.b : undefined;
  return { v: exact !== undefined ? Number(exact) : a.v ** e.v, b: exact, dim: null, u: null };
}

/** Évalue ; `work` : il y a eu un vrai calcul (opérateur, fonction, suffixe), pas une simple valeur. */
function run(src: string): { q: Q; work: boolean; game: boolean } | null {
  const tk = tokens(src);
  if (!tk || tk.length === 0) return null;
  let p = 0;
  let work = false;
  let game = false;
  const peek = () => tk[p];
  const word = (t: Tok | undefined) => (t && t.t !== "num" ? t.v : "");
  const id = () => (peek()?.t === "id" ? word(peek()) : "");
  const isOp = (v: string) => peek()?.t === "op" && word(peek()) === v;
  const isId = (v: string) => id().toLowerCase() === v;

  const expr = (): Q => {
    let a: Q = { ...term(), pct: false };
    while (isOp("+") || isOp("-")) {
      const sign = word(tk[p++]) === "+" ? 1 : -1;
      work = true;
      a = add(a, term(), sign);
    }
    return a;
  };
  const term = (): Q => {
    let r = unary();
    while (isOp("*") || isOp("/")) {
      const op = word(tk[p++]);
      work = true;
      const b = unary();
      r = op === "*" ? mul(r, { ...b, pct: false }) : div(r, b);
    }
    return r;
  };
  const unary = (): Q => {
    if (isOp("-")) { p++; const r = unary(); return { ...r, v: -r.v, b: r.b !== undefined ? -r.b : undefined }; }
    if (isOp("+")) { p++; return unary(); }
    return power();
  };
  const power = (): Q => {
    const base = postfix();
    if (!isOp("^")) return base;
    p++;
    work = true;
    return pow(base, unary());
  };
  const postfix = (): Q => {
    let q = primary();
    let pct = false;
    while (isOp("%")) { p++; q = num(q.v / 100); pct = true; work = true; }
    if (pct && (isId("de") || isId("of"))) { p++; return mul(q, unary()); }
    return pct ? { ...q, pct } : q;
  };
  const primary = (): Q => {
    const x = tk[p++] ?? fail();
    if (x.t === "num") {
      let q = x.q;
      if (x.sci) work = true;
      if (id() && q.dim === null) {
        const f = own(SUFFIX, id());
        if (f) { p++; work = true; const v = q.v * f; q = num(v, q.b !== undefined ? q.b * BigInt(f) : Number.isSafeInteger(v) ? BigInt(v) : undefined); }
        const e = f ? undefined : gameExp(id());
        if (e !== undefined) {
          p++; work = game = true;
          // Exact jusqu'à 6 décimales tapées (« 2,5 Sx »).
          const b = q.b !== undefined ? q.b * 10n ** BigInt(e) : BigInt(Math.round(q.v * 1e6)) * 10n ** BigInt(e - 6);
          q = num(q.v * 10 ** e, b);
        }
      }
      const u = id() && q.dim === null ? unit(id()) : undefined;
      if (u) { q = { v: q.v * u[1], dim: u[0], u: id().toLowerCase() }; p++; }
      return q;
    }
    if (x.t === "op" && x.v === "(") { const q = expr(); if (!isOp(")")) fail(); p++; return q; }
    if (x.t !== "id") return fail();
    const name = x.v.toLowerCase();
    if (name === "pi") { work = true; return num(Math.PI); }
    const fn = own(FUNCS, name) ?? fail();
    work = true;
    if (name === "sqrt" && !isOp("(")) return num(Math.sqrt(dimless(power()))); // « √9 »
    if (!isOp("(")) fail();
    p++;
    const args = [dimless(expr())];
    while (isOp(";")) { p++; args.push(dimless(expr())); }
    if (!isOp(")") || args.length < fn[0] || args.length > fn[1]) fail();
    p++;
    return num(fn[2](...args));
  };
  const dimless = (q: Q) => (q.dim ? fail() : q.v);

  try {
    const q = expr();
    return p === tk.length && (q.b !== undefined || Number.isFinite(q.v)) ? { q, work, game } : null;
  } catch { return null; }
}

/** Valeur d'une expression sans unité, `null` si elle est invalide, non finie ou porte une unité. */
export function evaluate(src: string): number | null {
  const r = run(src);
  return r && !r.q.dim ? r.q.v : null;
}

const fmt = (n: number, digits: number, grouping = true) =>
  new Intl.NumberFormat("fr-FR", { maximumSignificantDigits: digits, useGrouping: grouping }).format(n);
const SUP = "⁰¹²³⁴⁵⁶⁷⁸⁹";
const sup = (e: number) => (e < 0 ? "⁻" : "") + String(Math.abs(e)).replace(/\d/g, (d) => SUP[+d]);

/** Nombre lisible (séparateurs de milliers) et brut (sans séparateur) ; notation scientifique hors d'échelle. */
function show(q: Q, digits = 12): { text: string; copy: string } {
  const sci = (m: number, e: number) => ({ text: `${fmt(m, 7)} × 10${sup(e)}`, copy: `${fmt(m, 7, false)}e${e}` });
  if (q.b !== undefined && (q.b > BigInt(Number.MAX_SAFE_INTEGER) || -q.b > BigInt(Number.MAX_SAFE_INTEGER))) {
    const s = (q.b < 0n ? -q.b : q.b).toString();
    if (s.length <= 40) return { text: new Intl.NumberFormat("fr-FR").format(q.b), copy: q.b.toString() };
    // shortcut: mantisse tronquée (pas arrondie) au-delà de 40 chiffres, suffisant pour un ordre de grandeur.
    const r = sci(Number(`${s[0]}.${s.slice(1, 8)}`) * (q.b < 0n ? -1 : 1), s.length - 1);
    return { ...r, copy: q.b.toString() };
  }
  const a = Math.abs(q.v);
  if (a >= 1e15 || (a > 0 && a < 1e-6)) {
    const [m, e] = q.v.toExponential(6).split("e");
    return sci(Number(m), Number(e));
  }
  return { text: fmt(q.v, digits), copy: fmt(q.v, digits, false) };
}

/** « 1,01 Sp » : mantisse à 4 chiffres et plus grand suffixe de jeu sous la valeur ; `null` sous 1 000. */
function gameNotation(v: number): string | null {
  if (!Number.isFinite(v) || Math.abs(v) < 1000) return null;
  let n = Math.min(Math.floor(Math.log10(Math.abs(v)) / 3) - 1, GAME_LABELS.length - 1);
  let m = Number((v / 10 ** (3 * n + 3)).toPrecision(4));
  if (Math.abs(m) >= 1000 && n + 1 < GAME_LABELS.length) { n++; m = Number((m / 1000).toPrecision(4)); }
  return `${fmt(m, 4)} ${GAME_LABELS[n]}`;
}

/** « 3 h 15 », « 45 min », « 1 h 05 », « 2 min 30 s ». */
function duration(sec: number): string {
  const s = Math.round(Math.abs(sec));
  const [h, m, r] = [Math.floor(s / 3600), Math.floor((s % 3600) / 60), s % 60];
  const out = r ? `${h ? `${h} h ` : ""}${m} min ${r} s` : h ? `${h} h${m ? ` ${String(m).padStart(2, "0")}` : ""}` : `${m} min`;
  return (sec < 0 ? "−" : "") + out;
}

const HM = new Set(["h", "heure", "heures", "min", "minute", "minutes"]);

function format(q: Q): { text: string; copy: string } {
  if (q.dim === "clock") {
    const s = Math.round(((q.v % 86400) + 86400) % 86400 / 60) % 1440;
    const t = `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
    return { text: t, copy: t };
  }
  if (q.dim === "time" && q.u && HM.has(q.u)) { const t = duration(q.v); return { text: t, copy: t }; }
  if (!q.dim || !q.u) return show(q);
  const n = show(num(q.v / unit(q.u)![1]));
  return { text: `${n.text} ${q.u}`, copy: n.copy };
}

/** Résultat prêt à afficher (`title`) et à copier (`copy`, sans séparateur de milliers). */
export type CalcResult = { title: string; subtitle: string; copy: string };

const TO = /^(.+?)\s+(?:en|in|to|vers|->)\s+([a-zA-Zµ]+)$/i;

/**
 * « (12+8)*3 », « 15% de 240 », « 2h30 + 45min », « 18:45 + 2h », « 3 km + 500 m en m » ;
 * rien pour un nombre ou une durée seuls, ni pour une date « 2026-11-14 ».
 */
export function calc(text: string): CalcResult | null {
  const s = text.trim();
  if (!/\d/.test(s) || /^\d+(-\d+)+$/.test(s)) return null; // date ou référence
  const m = TO.exec(s);
  const target = m ? unit(m[2]) : undefined;
  const r = run(target ? m![1] : s);
  if (!r) return null;
  let out: { text: string; copy: string };
  if (target) {
    if (r.q.dim !== target[0]) return null;
    const n = show(num(r.q.v / target[1]), 6); // comme convertUnits
    out = { text: `${n.text} ${m![2]}`, copy: n.copy };
  } else if (r.work) out = format(r.q);
  else return null; // valeur seule : « 42 », « 1 000 000 », « 2h30 »
  const g = r.game && !target && !r.q.dim ? gameNotation(r.q.v) : null;
  if (g) return { title: `= ${g}`, subtitle: `${out.text} · Entrée pour copier`, copy: g.replace(/\s/g, "") };
  return { title: `= ${out.text}`, subtitle: `${s} · Entrée pour copier`, copy: out.copy };
}

/** Derniers calculs copiés (« = » seul les affiche) : 20 au plus, en localStorage, sans jamais échouer. */
export type CalcEntry = { q: string; title: string; copy: string };
const HISTORY_KEY = "oniris.calcHistory";
const HISTORY_MAX = 20;
export function loadHistory(): CalcEntry[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(HISTORY_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((e): e is CalcEntry => typeof e?.q === "string" && typeof e.title === "string" && typeof e.copy === "string").slice(0, HISTORY_MAX) : [];
  } catch { return []; }
}
export function pushHistory(e: CalcEntry): void {
  try { localStorage.setItem(HISTORY_KEY, JSON.stringify([e, ...loadHistory().filter((x) => x.q !== e.q)].slice(0, HISTORY_MAX))); } catch { /* stockage indisponible */ }
}

/* Unités : facteur vers l'unité de base de chaque grandeur (températures à part). */
const UNITS: Record<string, [dim: string, factor: number]> = {};
const def = (dim: string, factor: number, ...names: string[]) => { for (const n of names) UNITS[n] = [dim, factor]; };
def("len", 0.001, "mm"); def("len", 0.01, "cm"); def("len", 1, "m", "mètre", "mètres", "metre", "metres");
def("len", 1000, "km"); def("len", 0.0254, "in", "po", "pouce", "pouces"); def("len", 0.3048, "ft", "pied", "pieds");
def("len", 0.9144, "yd"); def("len", 1609.344, "mi", "mile", "miles");
def("mass", 0.001, "mg"); def("mass", 1, "g"); def("mass", 1000, "kg"); def("mass", 1e6, "t", "tonne", "tonnes");
def("mass", 453.59237, "lb", "lbs", "livre", "livres"); def("mass", 28.349523125, "oz");
def("vol", 0.001, "ml"); def("vol", 0.01, "cl"); def("vol", 1, "l", "litre", "litres"); def("vol", 3.785411784, "gal");
// Octets en puissances de 1024, comme l'Explorateur de Windows.
def("data", 1, "o", "b", "octet", "octets"); def("data", 1024, "ko", "kb"); def("data", 1024 ** 2, "mo", "mb");
def("data", 1024 ** 3, "go", "gb"); def("data", 1024 ** 4, "to", "tb");
def("time", 0.001, "ms"); def("time", 1, "s", "sec", "seconde", "secondes"); def("time", 60, "min", "minute", "minutes");
def("time", 3600, "h", "heure", "heures"); def("time", 86400, "j", "jour", "jours", "d"); def("time", 604800, "sem", "semaine", "semaines");
def("speed", 1 / 3.6, "km/h", "kmh"); def("speed", 1, "m/s"); def("speed", 0.44704, "mph");
const TEMPS: Record<string, "c" | "f" | "k"> = { "°c": "c", c: "c", "°f": "f", f: "f", k: "k" };

const toC = (v: number, u: "c" | "f" | "k") => (u === "c" ? v : u === "f" ? (v - 32) * 5 / 9 : v - 273.15);
const fromC = (v: number, u: "c" | "f" | "k") => (u === "c" ? v : u === "f" ? v * 9 / 5 + 32 : v + 273.15);

/** Une quantité « 5 km en mi », « 100 °F to °C » : nombre (ou calcul), unité, mot de liaison, unité. */
const CONV = /^(.+?)\s*([a-zA-Z°/µéè]+)\s+(?:en|in|to|vers|=|->)\s+([a-zA-Z°/µéè]+)$/i;

export function convertUnits(text: string): CalcResult | null {
  const m = CONV.exec(text.trim());
  if (!m) return null;
  const v = evaluate(m[1]);
  const [a, b] = [m[2].toLowerCase(), m[3].toLowerCase()];
  if (v === null) return null;
  const [ta, tb, ua, ub] = [own(TEMPS, a), own(TEMPS, b), unit(a), unit(b)];
  let out: number;
  if (ta && tb) out = fromC(toC(v, ta), tb);
  else if (ua && ub && ua[0] === ub[0]) out = (v * ua[1]) / ub[1];
  else return null;
  return { title: `= ${fmt(out, 6)} ${m[3]}`, subtitle: `${fmt(v, 12)} ${m[2]} en ${m[3]} · Entrée pour copier`, copy: fmt(out, 6, false) };
}

/** Devises de la BCE (Frankfurter) ; symboles courants en plus des codes. */
const CODES = "AUD BGN BRL CAD CHF CNY CZK DKK EUR GBP HKD HUF IDR ILS INR ISK JPY KRW MXN MYR NOK NZD PHP PLN RON SEK SGD THB TRY USD ZAR".split(" ");
const SYMBOLS: Record<string, string> = { "€": "EUR", euro: "EUR", euros: "EUR", $: "USD", dollar: "USD", dollars: "USD", "£": "GBP", "¥": "JPY", yen: "JPY" };
const code = (s: string) => SYMBOLS[s.toLowerCase()] ?? (CODES.includes(s.toUpperCase()) ? s.toUpperCase() : null);
const MONEY = /^(?:([€$£¥]|[a-z]{3})\s*)?(\d+(?:[.,]\d+)?)\s*([€$£¥]|[a-zé]+)?\s+(?:en|in|to|vers|=|->)\s+([€$£¥]|[a-zé]+)$/i;

export type MoneyQuery = { amount: number; from: string; to: string };

/** « 30 € en $ », « $12 en EUR », « 100 chf to eur » ; `null` si ce n'est pas une conversion de devises connue. */
export function parseMoney(text: string): MoneyQuery | null {
  const m = MONEY.exec(text.trim());
  if (!m || (m[1] ? m[3] : !m[3])) return null; // devise d'origine avant OU après le montant
  const from = code(m[1] ?? m[3]);
  const to = code(m[4]);
  if (!from || !to || from === to) return null;
  return { amount: Number(m[2].replace(",", ".")), from, to };
}

/** Conversion avec des taux « pour 1 EUR » ; `null` si une devise manque. */
export function convertMoney(q: MoneyQuery, rates: Record<string, number>): CalcResult | null {
  const [a, b] = [rates[q.from], rates[q.to]];
  if (!a || !b) return null;
  const out = (q.amount * b) / a;
  const money = (n: number, c: string, grouping = true) =>
    new Intl.NumberFormat("fr-FR", { style: "currency", currency: c, useGrouping: grouping }).format(n);
  return {
    title: `= ${money(out, q.to)}`,
    subtitle: `${money(q.amount, q.from)} en ${q.to} · taux BCE · Entrée pour copier`,
    copy: new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2, useGrouping: false }).format(out),
  };
}
