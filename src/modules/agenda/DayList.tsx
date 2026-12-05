import { useId, useState } from "react";
import { Coffee, X } from "lucide-react";
import { Empty } from "../../ui/Empty";
import { Floating } from "../../ui/Floating";
import { hhmm } from "../../lib/time";
import type { AgendaEvent, EventSource } from "./api";

const label = (s: EventSource) => (s.account ? `${s.calendar} (${s.account})` : s.calendar);

/** Pastilles des calendriers d'origine (plusieurs après fusion des doublons). */
function Sources({ e }: { e: AgendaEvent }) {
  const list = e.sources?.length ? e.sources : e.source !== "local" ? [{ calendar: e.calendar ?? "Google", account: null, color: e.color }] : [];
  if (list.length === 0) return null;
  const text = list.length > 1 ? `Dans ${list.length} calendriers : ${list.map(label).join(", ")}` : `Calendrier : ${label(list[0])}`;
  return (
    <span className="dl-src" title={text} aria-label={text} role="img">
      {list.slice(0, 4).map((s, i) => <i key={i} className="dot" style={{ background: s.color ?? undefined }} />)}
    </span>
  );
}

const VISIO = /https?:\/\/(?:meet\.google\.com|[\w.-]*zoom\.us|teams\.(?:microsoft|live)\.com|[\w.-]*webex\.com)\/[^\s<>"')]*/i;
const plain = (t: string) => t.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();

/** Infobulle d'un événement : texte brut uniquement (React échappe tout, les balises des notes sont retirées). */
function Details({ e, anchor, id }: { e: AgendaEvent; anchor: HTMLElement | null; id: string }) {
  const d = new Date(e.start_ms);
  const day = d.toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" });
  const when = e.all_day ? "toute la journée" : e.end_ms != null && e.end_ms > e.start_ms ? `${hhmm(d)} – ${hhmm(new Date(e.end_ms))}` : hhmm(d);
  const notes = e.notes ? plain(e.notes) : "";
  const visio = (e.location?.match(VISIO) ?? e.notes?.match(VISIO))?.[0].replace(/^https?:\/\//, "");
  const src = (e.sources?.length ? e.sources : e.calendar ? [{ calendar: e.calendar, account: null, color: e.color }] : []).map(label).join(", ");
  return (
    <Floating anchor={anchor} focus={false} id={id} role="tooltip" className="dl-tip">
      <b>{e.title}</b>
      <span>{day} · {when}</span>
      {e.location && <span>Lieu : {e.location}</span>}
      {src && <span>Calendrier : {src}</span>}
      {visio && <span>Visio : {visio}</span>}
      {notes && <p>{notes.length > 200 ? `${notes.slice(0, 200)}…` : notes}</p>}
    </Floating>
  );
}

function Row({ e, onDelete }: { e: AgendaEvent; onDelete: (id: number) => void }) {
  const [li, setLi] = useState<HTMLLIElement | null>(null);
  const [tip, setTip] = useState(false);
  const id = useId();
  return (
    <li ref={setLi} tabIndex={0} aria-describedby={tip ? id : undefined} onMouseEnter={() => setTip(true)} onMouseLeave={() => setTip(false)}
      onFocus={() => setTip(true)} onBlur={() => setTip(false)} onKeyDown={(k) => { if (k.key === "Escape" && tip) { k.stopPropagation(); setTip(false); } }}>
      <time>{e.all_day ? "Journée" : hhmm(new Date(e.start_ms))}</time>
      <Sources e={e} />
      <span className="dl-t">{e.title}{e.calendar && <small>{e.calendar}</small>}</span>
      {!e.readonly && <button type="button" aria-label={`Supprimer ${e.title}`} onClick={() => onDelete(e.id)}><X size={13} /></button>}
      {tip && <Details e={e} anchor={li} id={id} />}
    </li>
  );
}

export function DayList({ events, onDelete, loading = false }: { events: AgendaEvent[]; onDelete: (id: number) => void; loading?: boolean }) {
  if (loading) return <p className="dl-wait" role="status">Chargement de la journée…</p>;
  if (events.length === 0) return <Empty icon={Coffee} tint="#ffd60a">Rien de prévu, journée libre.</Empty>;
  return (
    <ul className="dl">
      {events.map((e) => <Row key={e.key} e={e} onDelete={onDelete} />)}
    </ul>
  );
}
