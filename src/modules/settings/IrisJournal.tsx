import { useCallback, useEffect, useState } from "react";
import { Copy, RefreshCw } from "lucide-react";
import { irisIpc, type JournalRow } from "../iris/api";
import { Group } from "./controls";

const STATUS: Record<string, [string, "ok" | "warn" | "bad" | "off"]> = {
  done: ["Succès", "ok"], failed: ["Échec", "bad"], rejected: ["Refusée", "warn"], expired: ["Expirée", "warn"],
  interrupted: ["Interrompue", "warn"], pending: ["En attente", "off"], running: ["En cours", "off"], undone: ["Annulée", "off"],
};
const LONG = 200;

/** Arguments/résultat JSON en « clé : valeur » lisible ; texte brut sinon. */
export function readable(raw: string | null): string {
  if (!raw) return "";
  try {
    const v: unknown = JSON.parse(raw);
    if (v && typeof v === "object" && !Array.isArray(v)) {
      return Object.entries(v).map(([k, x]) => `${k} : ${typeof x === "string" ? x : JSON.stringify(x)}`).join(" · ");
    }
    return typeof v === "string" ? v : JSON.stringify(v);
  } catch { return raw; }
}

const when = (ms: number) => new Date(ms).toLocaleString("fr-FR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit" });

/** Texte copiable pour le support (données locales, copiées seulement sur demande). */
export function entryText(r: JournalRow): string {
  if (r.kind === "message") return `[${when(r.ts_ms)}] ${r.label === "user" ? "Entendu" : "IRIS"} : ${r.detail}`;
  return `[${when(r.ts_ms)}] ${r.label} — ${STATUS[r.status ?? ""]?.[0] ?? r.status}\nArguments : ${readable(r.detail) || "(aucun)"}${r.result ? `\nRésultat : ${readable(r.result)}` : ""}`;
}

function Long({ text }: { text: string }) {
  const [all, setAll] = useState(false);
  if (text.length <= LONG) return <>{text}</>;
  return <>{all ? text : `${text.slice(0, LONG)}…`} <button type="button" className="jr-more" onClick={() => setAll(!all)}>{all ? "réduire" : "afficher plus"}</button></>;
}

export function IrisJournal() {
  const [rows, setRows] = useState<JournalRow[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [err, setErr] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const load = useCallback(() => {
    irisIpc.journal(failed).then((r) => { setRows(r); setErr(false); }, () => setErr(true));
  }, [failed]);
  useEffect(load, [load]);
  const copy = (r: JournalRow) => navigator.clipboard.writeText(entryText(r)).then(() => setNote("Entrée copiée."), () => setNote("Copie impossible."));
  return (
    <Group title="Journal d'IRIS" note={note ? <span role="status">{note}</span> : "Affichage local seulement : rien n'est envoyé. Une entrée n'est copiée que si tu le demandes."}>
      <div className="set-row diag-tools">
        <label className="jr-check"><input type="checkbox" checked={failed} onChange={(e) => setFailed(e.target.checked)} />Échecs seulement</label>
        <button type="button" className="acc-btn" onClick={load}><RefreshCw size={13} />Rafraîchir</button>
      </div>
      {err ? <div className="set-row"><span className="set-desc">Journal illisible pour le moment.</span></div>
        : !rows ? <div className="set-row"><span className="set-desc">Chargement…</span></div>
          : rows.length === 0 ? <div className="set-row"><span className="set-desc">{failed ? "Aucun échec récent." : "Rien à afficher pour le moment."}</span></div>
            : rows.map((r, i) => {
              const [word, level] = r.kind === "action" ? STATUS[r.status ?? ""] ?? [r.status ?? "?", "off"] : ["", "off"];
              return (
                <div key={`${r.kind}-${r.ts_ms}-${i}`} className="set-row diag-row jr-row" data-level={r.kind === "action" ? level : "off"}>
                  <span className="diag-dot" aria-hidden />
                  <div className="set-txt">
                    <span className="set-label">{r.kind === "message" ? (r.label === "user" ? "IRIS a entendu" : "IRIS a répondu") : r.label}
                      <span className="jr-time">{when(r.ts_ms)}</span>{word && <span className="sr-only"> — {word}</span>}</span>
                    <p className="set-desc"><Long text={r.kind === "message" ? r.detail : readable(r.detail) || "(sans argument)"} /></p>
                    {r.result && <p className="set-desc"><b>{word === "Échec" ? "Erreur" : "Résultat"} :</b> <Long text={readable(r.result)} /></p>}
                  </div>
                  <div className="set-ctl"><button type="button" className="acc-btn" aria-label="Copier cette entrée" onClick={() => void copy(r)}><Copy size={13} /></button></div>
                </div>
              );
            })}
    </Group>
  );
}
