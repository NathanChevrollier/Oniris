import { ArrowDown, ArrowUp } from "lucide-react";
import { orderHeader } from "../../lib/settings";
import { Group, useSet } from "./controls";

const LABELS: Record<string, string> = {
  sound: "Son et volume", mixer: "Mélangeur", bluetooth: "Bluetooth", wifi: "Wi-Fi", output: "Sortie audio",
  dnd: "Ne pas déranger", nightlight: "Éclairage nocturne", tasks: "Gestionnaire des tâches", winsettings: "Paramètres Windows", power: "Alimentation",
};

/** Ordre et visibilité des icônes de la rangée de contrôles rapides (cases + boutons monter/descendre, tout au clavier). */
export function HeaderItems() {
  const { s, save } = useSet();
  const items = orderHeader(s.header_items);
  const set = (next: typeof items) => void save({ header_items: next });
  const move = (i: number, d: number) => { const n = [...items]; [n[i], n[i + d]] = [n[i + d], n[i]]; set(n); };
  return (
    <Group title="Barre du haut" note="Les icônes sous l'horloge : coche pour afficher, flèches pour réordonner. Les réglages d'Oniris restent toujours accessibles.">
      <ul className="set-hdr" aria-label="Icônes de la barre du haut">
        {items.map((it, i) => {
          const name = LABELS[it.id] ?? it.id;
          return (
            <li key={it.id}>
              <label><input type="checkbox" checked={it.visible} onChange={() => set(items.map((x) => (x.id === it.id ? { ...x, visible: !x.visible } : x)))} />{name}</label>
              <button type="button" className="acc-icon" aria-label={`Monter ${name}`} disabled={i === 0} onClick={() => move(i, -1)}><ArrowUp size={14} /></button>
              <button type="button" className="acc-icon" aria-label={`Descendre ${name}`} disabled={i === items.length - 1} onClick={() => move(i, 1)}><ArrowDown size={14} /></button>
            </li>
          );
        })}
      </ul>
    </Group>
  );
}
