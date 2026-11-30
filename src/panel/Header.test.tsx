import { render, screen, cleanup, act, fireEvent } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { it, expect, vi, afterEach, beforeEach } from "vitest";
import { PinButton, SleepButton } from "./Header";
import { IrisOrb, IrisStatusLine } from "../modules/iris/IrisReply";
import { usePanelStore } from "./store";
import { ipc } from "../lib/ipc";
import { DEFAULT_SETTINGS } from "../lib/settings";
import { voiceIpc } from "../modules/voice/api";

const handlers: Record<string, (p: unknown) => void> = {};
vi.mock("../lib/ipc", async (orig) => ({
  ...(await orig<typeof import("../lib/ipc")>()),
  listen: (event: string, cb: (e: { payload: unknown }) => void) => { handlers[event] = (payload) => cb({ payload }); return Promise.resolve(() => {}); },
}));

beforeEach(() => {
  usePanelStore.setState({ open: true, pinned: false });
  vi.spyOn(ipc, "panelPin").mockResolvedValue();
  vi.spyOn(ipc, "getSettings").mockResolvedValue(DEFAULT_SETTINGS);
  vi.spyOn(voiceIpc, "isPaused").mockResolvedValue(false);
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("la punaise bascule « Garder ouvert » (état de session) et prévient Rust", async () => {
  render(<PinButton />);
  const pin = screen.getByRole("button", { name: "Garder ouvert" });
  expect(pin).toHaveAttribute("aria-pressed", "false");
  await userEvent.click(pin);
  expect(ipc.panelPin).toHaveBeenCalledWith(true);
  expect(usePanelStore.getState().pinned).toBe(true);
  expect(screen.getByRole("button", { name: "Ne plus garder ouvert" })).toHaveAttribute("aria-pressed", "true");
});

it("clic droit : menu à 2 options, dont « Rester ouvert sur les autres écrans » enregistré ; Échap le ferme", async () => {
  const save = vi.spyOn(ipc, "saveSettings").mockResolvedValue();
  render(<PinButton />);
  fireEvent.contextMenu(screen.getByRole("button", { name: "Garder ouvert" }));
  const items = screen.getAllByRole("menuitemcheckbox");
  expect(items).toHaveLength(2);
  expect(items[0]).toHaveFocus();
  await userEvent.click(screen.getByRole("menuitemcheckbox", { name: /autres écrans/ }));
  await vi.waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({ panel_keep_on_other_screen: true })));
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.contextMenu(screen.getByRole("button", { name: "Garder ouvert" }));
  const esc = vi.fn();
  window.addEventListener("keydown", esc);
  await userEvent.keyboard("{Escape}");
  window.removeEventListener("keydown", esc);
  expect(screen.queryByRole("menu")).toBeNull();
  expect(esc).not.toHaveBeenCalled(); // Échap ferme le menu, pas le panneau
  expect(screen.getByRole("button", { name: "Garder ouvert" })).toHaveFocus();
});

it("veille d'IRIS : le bouton bascule, la sphère s'endort, la ligne d'état dit « En veille » ; le menu de l'icône synchronise", async () => {
  const set = vi.spyOn(voiceIpc, "setPaused").mockResolvedValue();
  const { container } = render(<><SleepButton /><IrisOrb size={30} /><IrisStatusLine /></>);
  const btn = screen.getByRole("button", { name: "IRIS en veille" });
  await userEvent.click(btn);
  expect(set).toHaveBeenCalledWith(true);
  expect(btn).toHaveAttribute("aria-pressed", "true");
  expect(container.querySelector<HTMLElement>(".orb")!.dataset.state).toBe("asleep");
  expect(screen.getByRole("status")).toHaveTextContent("En veille");
  // Décochée dans le menu de l'icône : Rust émet l'événement.
  act(() => handlers["oniris://voice-paused"](false));
  expect(btn).toHaveAttribute("aria-pressed", "false");
  expect(container.querySelector<HTMLElement>(".orb")!.dataset.state).toBe("idle");
  act(() => handlers["oniris://voice-paused"](true));
  expect(btn).toHaveAttribute("aria-pressed", "true");
  // Refus de Rust : retour à l'état précédent.
  set.mockRejectedValueOnce(new Error("x"));
  await userEvent.click(btn);
  await vi.waitFor(() => expect(btn).toHaveAttribute("aria-pressed", "true"));
  act(() => handlers["oniris://voice-paused"](false));
});
