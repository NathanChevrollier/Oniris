import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";

const GAP = 6, EDGE = 8;

/**
 * Popover en portail (document.body, position fixed) ancré à un élément : au-dessus de tout, retourné
 * vers le haut si la place manque en bas, toujours dans le viewport. Avec `onClose` : Échap, clic
 * ou focus à l'extérieur ferment, et le focus revient à l'ancre (sauf `focus={false}`, ex. infobulle).
 */
export function Floating({ anchor, onClose, align = "start", focus = true, className = "", children, ...aria }: {
  anchor: HTMLElement | null; onClose?: () => void; align?: "start" | "end"; focus?: boolean; className?: string; children: ReactNode;
  role?: string; id?: string; "aria-label"?: string;
}) {
  const el = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;

  // Repositionné à chaque rendu, au redimensionnement et au défilement (tuiles défilantes).
  const place = () => {
    const m = el.current;
    if (!m || !anchor) return;
    const a = anchor.getBoundingClientRect(), vw = window.innerWidth, vh = window.innerHeight;
    m.style.maxHeight = ""; // mesure à hauteur naturelle
    const w = m.offsetWidth, h = m.offsetHeight;
    const below = vh - a.bottom - GAP - EDGE, above = a.top - GAP - EDGE;
    const up = h > below && above > below;
    const room = Math.max(80, up ? above : below);
    const left = align === "end" ? a.right - w : a.left;
    m.style.left = `${Math.max(EDGE, Math.min(left, vw - w - EDGE))}px`;
    m.style.maxHeight = `${room}px`;
    const used = Math.min(h, room);
    m.style.top = `${up ? a.top - GAP - used : a.bottom + GAP}px`;
  };
  useLayoutEffect(place);
  useEffect(() => {
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => { window.removeEventListener("resize", place); window.removeEventListener("scroll", place, true); };
  });

  useEffect(() => {
    if (!onClose) return;
    const inside = (t: EventTarget | null) => t instanceof Node && (!!el.current?.contains(t) || !!anchor?.contains(t));
    const down = (e: Event) => { if (!inside(e.target)) close.current?.(); };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault(); e.stopPropagation(); // le panneau ne se ferme pas du même coup
      close.current?.();
      if (focus) (anchor?.matches("button") ? anchor : anchor?.querySelector<HTMLElement>("button"))?.focus();
    };
    document.addEventListener("mousedown", down);
    document.addEventListener("focusin", down);
    document.addEventListener("keydown", key, true);
    if (focus) el.current?.querySelector<HTMLElement>("input,button:not(:disabled)")?.focus();
    return () => { document.removeEventListener("mousedown", down); document.removeEventListener("focusin", down); document.removeEventListener("keydown", key, true); };
  }, [anchor, focus, !onClose]); // eslint-disable-line react-hooks/exhaustive-deps

  return createPortal(<div ref={el} className={`flt ${className}`} {...aria}>{children}</div>, document.body);
}
