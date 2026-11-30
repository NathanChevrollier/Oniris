import { useRef, useState } from "react";
import { Check, Headphones } from "lucide-react";
import { pcIpc, usePoll, type Output } from "./QuickControls";

/** Choix de la sortie audio par défaut en un clic (casque, enceintes…) ; liste relue tant que le menu est ouvert. */
export function OutputPicker({ open: panelOpen, onError, onChanged }: { open: boolean; onError: (e: unknown) => void; onChanged: () => void }) {
  const [open, setOpen] = useState(false);
  const [outs, setOuts] = useState<Output[] | null>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const show = open && panelOpen;
  const load = () => { pcIpc.outputs().then(setOuts, (e) => { setOuts([]); onError(e); }); };
  usePoll(show, load);
  const pick = (o: Output) => {
    if (o.default) return setOpen(false);
    setOuts((l) => l && l.map((x) => ({ ...x, default: x.id === o.id })));
    setOpen(false);
    pcIpc.setDefaultOutput(o.id).then(onChanged, (e) => { load(); onError(e); });
  };
  return (
    <div className="qc-power" ref={wrap} onBlur={(e) => { if (!wrap.current?.contains(e.relatedTarget as Node | null)) setOpen(false); }}
      onKeyDown={(e) => { if (e.key === "Escape" && open) { e.stopPropagation(); setOpen(false); wrap.current?.querySelector<HTMLElement>(".qc-btn")?.focus(); } }}>
      <button type="button" className="qc-btn" aria-label="Sortie audio" title="Choisir la sortie audio" aria-expanded={show} aria-haspopup="true" onClick={() => setOpen(!open)}>
        <Headphones size={14} />
      </button>
      {show && (
        <div className="qc-menu" role="group" aria-label="Sortie audio">
          {!outs ? <p className="mx-empty">Lecture…</p> : outs.length === 0 ? <p className="mx-empty">Aucune sortie audio active.</p>
            : outs.map((o) => (
              <button type="button" key={o.id} aria-pressed={o.default} className={o.default ? "armed" : undefined} onClick={() => pick(o)}>
                <span className="qc-chk">{o.default && <Check size={13} aria-hidden="true" />}</span>{o.name}
              </button>
            ))}
        </div>
      )}
    </div>
  );
}
