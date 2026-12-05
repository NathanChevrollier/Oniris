import { render, screen, cleanup, waitFor } from "@testing-library/react";
import { it, expect, vi, afterEach } from "vitest";
import { Panel } from "./Panel";
import { CardGrid } from "./CardGrid";
import { invoke, ipc, listen } from "../lib/ipc";
import { DEFAULT_SETTINGS, type Settings } from "../lib/settings";

vi.mock("../lib/ipc", async (orig) => ({
  ...(await orig<typeof import("../lib/ipc")>()),
  isTauri: true,
  invoke: vi.fn(() => new Promise(() => {})),
  listen: vi.fn(() => Promise.resolve(() => {})),
}));
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("tuile masquée : non rendue, la grille se resserre", () => {
  const { container } = render(<CardGrid hidden={["mails", "notes", "inconnue"]} />);
  expect(screen.queryByText("Mails")).toBeNull();
  expect(screen.queryByText("Notes")).toBeNull();
  expect(screen.getByText("Agenda")).toBeInTheDocument();
  expect(container.querySelectorAll(".card")).toHaveLength(7);
  render(<CardGrid hidden={["music", "mails", "agenda", "projects", "pc", "vps"]} />, { container });
  expect(container.querySelector(".grid")).toHaveAttribute("data-rows", "1");
});

const panelWith = async (patch: Partial<Settings>) => {
  vi.mocked(listen).mockResolvedValue(() => {});
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  vi.spyOn(ipc, "getSettings").mockResolvedValue({ ...DEFAULT_SETTINGS, ...patch });
  render(<Panel />);
};
const dock = () => screen.getByRole("navigation", { name: "Fenêtres ouvertes" });

it("dock : sous la frise par défaut, sous la barre de recherche si demandé", async () => {
  await panelWith({});
  const palette = document.querySelector(".palette")!;
  expect(dock().compareDocumentPosition(palette) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  cleanup();
  await panelWith({ dock_below_search: true });
  await waitFor(() => expect(document.querySelector(".palette")!.compareDocumentPosition(dock()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy());
});

it("« Essaie » masqué par l'interrupteur", async () => {
  await panelWith({});
  expect(screen.getByText("Essaie :")).toBeInTheDocument();
  cleanup();
  await panelWith({ show_try: false });
  await waitFor(() => expect(screen.queryByText("Essaie :")).toBeNull());
});

it("briefing masqué par l'interrupteur", async () => {
  await panelWith({ show_briefing: false });
  await waitFor(() => expect(document.querySelector(".brief")).toBeNull());
});
