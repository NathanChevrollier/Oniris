import { render, screen, cleanup } from "@testing-library/react";
import { it, expect, afterEach } from "vitest";
import { CardGrid, pack } from "./CardGrid";

afterEach(cleanup);

it("affiche l'emplacement fourni, « Bientôt » pour les autres, dans l'ordre", () => {
  render(<CardGrid slots={{ agenda: <p>MON AGENDA</p> }} />);
  expect(screen.getByText("MON AGENDA")).toBeTruthy();
  expect(screen.getAllByText("Bientôt")).toHaveLength(8);
  cleanup();
  const { container } = render(<CardGrid slots={{}} />);
  const titles = [...container.querySelectorAll(".card h3")].map((n) => n.textContent);
  const order = ["En lecture", "Mails", "Agenda", "Projets", "Ce PC", "VPS et favoris", "Notes", "Presse-papiers", "Minuteur"];
  const found = order.map((t) => titles.indexOf(t));
  expect(found.every((i) => i >= 0)).toBe(true);
  expect([...found].sort((a, b) => a - b)).toEqual(found);
});

it("chaque carte a un en-tête fixe et un corps défilant", () => {
  const { container } = render(<CardGrid slots={{}} />);
  for (const card of container.querySelectorAll(".grid>.card")) {
    expect(card.firstElementChild?.tagName).toBe("H3");
    expect(card.lastElementChild).toHaveClass("card-body", "scroll-area");
  }
});

it("pack : rangées pleines de 12 colonnes, sans trou, quelles que soient les tuiles masquées ou compactes", () => {
  const sum = (r: { span: number }[]) => r.reduce((n, t) => n + t.span, 0);
  const all = ["music", "mails", "agenda", "projects", "pc", "vps", "notes", "clipboard", "timer"] as const;
  expect(pack(all).map((r) => r.map((t) => t.span))).toEqual([[4, 5, 3], [6, 3, 3], [4, 5, 3]]);
  // Mails sans compte : 3 colonnes, la place libérée va aux voisines.
  const row1 = pack(all, ["mails"])[0];
  expect(row1.find((t) => t.id === "mails")?.span).toBe(3);
  expect(sum(row1)).toBe(12);
  for (const hidden of [["agenda"], ["mails", "notes"], ["music", "projects", "timer"], all.slice(1)]) {
    const rows = pack(all.filter((id) => !hidden.includes(id)));
    for (const r of rows) expect(sum(r)).toBe(12);
    expect(rows.flat().every((t) => t.span >= 3)).toBe(true);
  }
});
