import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { it, expect, vi, afterEach, beforeEach } from "vitest";
import { WindowDock } from "./WindowDock";
import { usePanelStore } from "../../panel/store";
import { windowsIpc, workspacesIpc, type AppGroup } from "./api";

const win = (id: number, title: string, extra = {}) => ({ id, title, state: "normal" as const, foreground: false, ...extra });
const groups: AppGroup[] = [
  { key: "c:\\code.exe", name: "Code", windows: [win(1, "main.rs - Code", { foreground: true })] },
  { key: "c:\\chrome.exe", name: "Chrome", windows: [win(2, "GitHub"), win(3, "Docs")] },
];

beforeEach(() => {
  usePanelStore.setState({ open: true });
  vi.spyOn(windowsIpc, "list").mockResolvedValue(groups);
  vi.spyOn(windowsIpc, "icon").mockResolvedValue(null);
  vi.spyOn(windowsIpc, "focus").mockResolvedValue();
  vi.spyOn(windowsIpc, "close").mockResolvedValue();
  vi.spyOn(workspacesIpc, "list").mockResolvedValue([{ id: 7, name: "Dev", windows: 3, apps: ["Code"] }]);
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("clic : premier plan ; clic du milieu : fermeture polie", async () => {
  render(<WindowDock />);
  const code = await screen.findByRole("button", { name: "main.rs - Code" });
  await userEvent.click(code);
  expect(windowsIpc.focus).toHaveBeenCalledWith(1);
  fireEvent(code, new MouseEvent("auxclick", { bubbles: true, button: 1 }));
  expect(windowsIpc.close).toHaveBeenCalledWith(1);
});

it("plusieurs fenêtres : un menu liste les titres", async () => {
  render(<WindowDock />);
  await userEvent.click(await screen.findByRole("button", { name: "Chrome · 2 fenêtres" }));
  expect(windowsIpc.focus).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("menuitem", { name: "Docs" }));
  expect(windowsIpc.focus).toHaveBeenCalledWith(3);
});

it("pas de relevé panneau fermé", async () => {
  usePanelStore.setState({ open: false });
  render(<WindowDock />);
  await Promise.resolve();
  expect(windowsIpc.list).not.toHaveBeenCalled();
});

it("espaces : restaurer, enregistrer et supprimer avec confirmation", async () => {
  vi.spyOn(workspacesIpc, "restore").mockResolvedValue({ message: "Espace « Dev » restauré" });
  vi.spyOn(workspacesIpc, "save").mockResolvedValue();
  vi.spyOn(workspacesIpc, "remove").mockResolvedValue();
  render(<WindowDock />);
  await userEvent.click(screen.getByRole("button", { name: /Espaces/ }));
  await userEvent.click(await screen.findByText("Dev"));
  expect(workspacesIpc.restore).toHaveBeenCalledWith("Dev");
  expect(await screen.findByText("Espace « Dev » restauré")).toBeTruthy();
  await userEvent.type(screen.getByLabelText("Nom du nouvel espace"), "Jeu");
  await userEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  await waitFor(() => expect(workspacesIpc.save).toHaveBeenCalledWith("Jeu"));
  await userEvent.click(screen.getByRole("button", { name: "Supprimer Dev" }));
  expect(workspacesIpc.remove).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "Confirmer la suppression de Dev" }));
  await waitFor(() => expect(workspacesIpc.remove).toHaveBeenCalledWith(7));
});

it("la popup d'une appli est rendue hors de la bande (portail) et se ferme sur Échap", async () => {
  const { container } = render(<WindowDock />);
  const chrome = await screen.findByRole("button", { name: /Chrome · 2 fenêtres/ });
  await userEvent.click(chrome);
  const menu = screen.getByRole("menu", { name: "Chrome" });
  expect(container.contains(menu)).toBe(false);
  expect(menu.parentElement).toBe(document.body);
  await userEvent.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).toBeNull();
  expect(chrome).toHaveFocus();
});
