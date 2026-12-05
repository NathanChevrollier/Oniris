import { useState } from "react";
import { Check, Headphones } from "lucide-react";
import { Floating } from "../ui/Floating";
import { pcIpc, usePoll, type Output } from "./QuickControls";

/** Choix de la sortie audio par défaut en un clic (casque, enceintes…) ; liste relue tant que le menu est ouvert. */
export function OutputPicker({ open: panelOpen, onError, onChanged }: { open: boolean; onError: (e: unknown) => void; onChanged: () => void }) {
  const [open, setOpen] = useState(false);
  const [outs, setOuts] = useState<Output[] | null>(null);
  const [wrap, setWrap] = useState<HTMLDivElement | null>(null);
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
    <div className="qc-power" ref={setWrap}>
      <button type="button" className={`qc-btn${show ? " on" : ""}`} aria-label="Sortie audio" title="Choisir la sortie audio" aria-expanded={show} aria-haspopup="true" onClick={() => setOpen(!open)}>
        <Headphones size={14} />
      </button>
      {show && (
        <Floating anchor={wrap} align="end" onClose={() => setOpen(false)} className="qc-menu qc-out" role="group" aria-label="Sortie audio">
          {!outs ? <p className="mx-empty">Lecture…</p> : outs.length === 0 ? <p className="mx-empty">Aucune sortie audio active.</p>
            : outs.map((o) => (
              <button type="button" key={o.id} aria-pressed={o.default} title={o.name} className={o.default ? "armed" : undefined} onClick={() => pick(o)}>
                <span className="qc-chk">{o.default && <Check size={13} aria-hidden="true" />}</span><span className="qc-name">{o.name}</span>
              </button>
            ))}
        </Floating>
      )}
    </div>
  );
}
