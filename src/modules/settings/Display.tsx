import { useId } from "react";
import { Choice, Group, Row, Toggle, useSet } from "./controls";

/** Tuiles du panneau (ids de `SlotId`) et sous-éléments masquables, dans l'ordre d'affichage. */
export const SHOWN: [id: string, label: string, desc?: string][] = [
  ["music", "En lecture"], ["mails", "Mails"], ["agenda", "Agenda"], ["projects", "Projets"], ["pc", "Ce PC"],
  ["vps", "VPS et favoris"], ["sites", "Sites à surveiller", "Dans la tuile « VPS et favoris ». Vide, ce bloc se cache de lui-même."],
  ["notes", "Notes"], ["clipboard", "Presse-papiers"], ["timer", "Minuteur"],
];

function Shown({ id, label, desc }: { id: string; label: string; desc?: string }) {
  const { s, save } = useSet();
  const dom = useId();
  const on = !s.hidden_cards.includes(id);
  return (
    <Row label={label} desc={desc} id={dom}>
      <input id={dom} type="checkbox" className="set-switch" checked={on}
        onChange={(e) => void save({ hidden_cards: e.target.checked ? s.hidden_cards.filter((c) => c !== id) : [...s.hidden_cards, id] })} />
    </Row>
  );
}

/** Catégorie Général : en-tête du panneau, emplacement des fenêtres ouvertes et tuiles affichées. */
export function Display() {
  return (
    <>
      <Group title="Panneau">
        <Toggle k="show_briefing" label="Afficher le briefing" desc="Le message d'IRIS tout en haut du panneau, avec ses boutons d'action." />
        <Toggle k="show_try" label="Afficher les suggestions « Essaie »" desc="Les exemples de demandes sous la barre de recherche, quand elle est vide." />
        <Choice k="dock_position" label="Barre des fenêtres ouvertes" options={[["timeline", "À droite de la frise"], ["row", "Rangée sous la frise"], ["search", "Sous la barre de recherche"]]} />
      </Group>
      <Group title="Éléments affichés" note="Une tuile décochée disparaît du panneau et les autres se serrent.">
        {SHOWN.map(([id, label, desc]) => <Shown key={id} id={id} label={label} desc={desc} />)}
      </Group>
    </>
  );
}
