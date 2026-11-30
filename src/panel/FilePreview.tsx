import { useEffect, useState } from "react";
import { invoke, isTauri } from "../lib/ipc";

/** Miroir de `modules::preview::Preview`. */
type Preview = { size: number; modified: number | null } & ({ kind: "image"; src: string } | { kind: "text"; text: string; truncated: boolean } | { kind: "meta" });

const size = (n: number) => (n < 1024 ? `${n} o` : n < 1024 ** 2 ? `${(n / 1024).toFixed(1)} Ko` : n < 1024 ** 3 ? `${(n / 1024 ** 2).toFixed(1)} Mo` : `${(n / 1024 ** 3).toFixed(1)} Go`).replace(".", ",");

/** Aperçu du fichier sélectionné : image, début du texte ou, sinon, taille et date. Lecture bornée côté Rust. */
export function FilePreview({ path, type }: { path: string; type: string | null }) {
  const [p, setP] = useState<Preview | "error" | null>(null);
  useEffect(() => {
    setP(null);
    if (!isTauri) return;
    let alive = true;
    invoke<Preview>("search_preview", { path }).then((r) => alive && setP(r), () => alive && setP("error"));
    return () => { alive = false; };
  }, [path]);
  const name = path.slice(path.lastIndexOf("\\") + 1);
  return (
    <div className="pal-prev" role="region" aria-label={`Aperçu de ${name}`}>
      <div className="pal-prev-head">
        <span className="pal-prev-name" title={path}>{name}</span>
        {p && p !== "error" && <span className="pal-prev-meta">{[type, size(p.size), p.modified ? new Date(p.modified).toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" }) : null].filter(Boolean).join(" · ")}</span>}
      </div>
      {p === "error" ? <p className="pal-prev-empty">Aperçu impossible.</p>
        : p === null ? <p className="pal-prev-empty">Chargement…</p>
        : p.kind === "image" ? <img className="pal-prev-img" src={p.src} alt="" />
        : p.kind === "text" ? <pre className="pal-prev-text">{p.text}{p.truncated ? "\n…" : ""}</pre>
        : <p className="pal-prev-empty">Pas d'aperçu pour ce type de fichier.</p>}
    </div>
  );
}
