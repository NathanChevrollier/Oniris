import { Fragment, type CSSProperties, type ReactNode } from "react";
import { CalendarDays, ClipboardList, Cpu, FolderGit2, Mail, Music, Server, StickyNote, Timer, type LucideIcon } from "lucide-react";
import { Card } from "../ui/Card";

export type SlotId = "music" | "mails" | "agenda" | "projects" | "pc" | "vps" | "notes" | "timer" | "clipboard";

// Disposition de la maquette (3 rangées de 12 colonnes) ; chaque plan remplace son emplacement par sa carte.
const SLOTS: Record<SlotId, { title: string; span: 3 | 4 | 5 | 6; icon: LucideIcon; tint: string; hint?: string }> = {
  music: { title: "En lecture", span: 4, icon: Music, tint: "#ff7448", hint: "Ta musique, sans quitter ce que tu fais" },
  mails: { title: "Mails", span: 5, icon: Mail, tint: "#0a84ff", hint: "Tes boîtes, triées par IRIS" },
  agenda: { title: "Agenda", span: 3, icon: CalendarDays, tint: "#ffd60a" },
  projects: { title: "Projets", span: 6, icon: FolderGit2, tint: "#30d158", hint: "Reprendre là où tu t'étais arrêté" },
  pc: { title: "Ce PC", span: 3, icon: Cpu, tint: "#64d2ff" },
  vps: { title: "VPS et favoris", span: 3, icon: Server, tint: "#bf5af2", hint: "Tes sites, d'un coup d'œil" },
  notes: { title: "Notes", span: 4, icon: StickyNote, tint: "#ffd60a" },
  clipboard: { title: "Presse-papiers", span: 5, icon: ClipboardList, tint: "#64d2ff" },
  timer: { title: "Minuteur", span: 3, icon: Timer, tint: "#ff7448" },
};
const ORDER: SlotId[] = ["music", "mails", "agenda", "projects", "pc", "vps", "notes", "clipboard", "timer"];

export function SoonCard({ id, delay }: { id: SlotId; delay?: number }) {
  const { title, span, icon: Icon, tint, hint } = SLOTS[id];
  return (
    <Card title={title} span={span} delay={delay}>
      <div className="slot-soon" style={{ "--tint": tint } as CSSProperties}>
        <span className="slot-soon-ico"><Icon size={22} strokeWidth={1.75} /></span>
        <span className="slot-soon-t">Bientôt</span>
        {hint && <small>{hint}</small>}
      </div>
    </Card>
  );
}

/** Range les tuiles en rangées de 12 colonnes : chaque rangée prend, dans l'ordre, les premières tuiles qui y tiennent
 * (une tuile compacte compte 3 colonnes), puis la place restante va aux tuiles non compactes, les plus larges d'abord :
 * jamais de trou, jamais de tuile plus étroite que sa largeur de base. */
export function pack(ids: readonly SlotId[], compact: readonly string[] = []): { id: SlotId; span: number }[][] {
  const base = (id: SlotId) => (compact.includes(id) ? 3 : SLOTS[id].span);
  const rest = [...ids];
  const rows: { id: SlotId; span: number }[][] = [];
  while (rest.length) {
    const row: { id: SlotId; span: number }[] = [];
    let used = 0;
    for (let i = 0; i < rest.length; ) {
      if (used + base(rest[i]) <= 12) { row.push({ id: rest[i], span: base(rest[i]) }); used += base(rest[i]); rest.splice(i, 1); } else i++;
    }
    const grow = row.filter((t) => !compact.includes(t.id)).sort((a, b) => b.span - a.span);
    const takers = grow.length ? grow : row;
    for (let k = 0; used < 12; k++, used++) takers[k % takers.length].span++;
    rows.push(row);
  }
  return rows;
}

/** Grille de 12 colonnes (panel.css) ; un emplacement sans carte affiche « Bientôt ». Les tuiles masquées sont retirées
 * et `compact` (ex. mails sans compte) réduit une tuile : `pack` répartit la place, une règle par position l'applique. */
export function CardGrid({ slots = {}, hidden = [], compact = [] }: { slots?: Partial<Record<SlotId, ReactNode>>; hidden?: readonly string[]; compact?: readonly string[] }) {
  const rows = pack(ORDER.filter((id) => !hidden.includes(id)), compact);
  const tiles = rows.flat();
  // Les cartes viennent des modules (leur classe sN est la largeur hors grille) : la largeur calculée passe par :nth-child.
  const css = tiles.map((t, i) => `.grid>.card:nth-child(${i + 1}){grid-column:span ${t.span}}`).join("");
  return (
    <>
      <style>{css}</style>
      <div className="grid" data-rows={Math.min(3, Math.max(1, rows.length))}>
        {tiles.map(({ id }, i) => <Fragment key={id}>{slots[id] ?? <SoonCard id={id} delay={0.05 * (i + 1)} />}</Fragment>)}
      </div>
    </>
  );
}
