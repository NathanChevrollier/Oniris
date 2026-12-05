import { render, screen, cleanup, fireEvent } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { it, expect, vi, afterEach, beforeEach } from "vitest";
import { pcIpc, QuickControls } from "./QuickControls";
import { HEADER_IDS, orderHeader } from "../lib/settings";
import { usePanelStore } from "./store";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });
beforeEach(() => usePanelStore.setState({ open: true }));

function setup(bluetooth: boolean | null = false) {
  vi.spyOn(pcIpc, "sound").mockResolvedValue({ volume: { percent: 40, muted: false } });
  vi.spyOn(pcIpc, "state").mockResolvedValue({ volume: { percent: 40, muted: false }, bluetooth });
  const power = vi.spyOn(pcIpc, "power").mockResolvedValue();
  render(<QuickControls />);
  return { power };
}

it("l'extinction demande un second clic, le verrouillage non", async () => {
  const { power } = setup();
  await userEvent.click(screen.getByRole("button", { name: "Alimentation" }));
  await userEvent.click(screen.getByRole("button", { name: "Éteindre" }));
  expect(power).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "Confirmer l'extinction" }));
  expect(power).toHaveBeenCalledWith("shutdown");
  await userEvent.click(screen.getByRole("button", { name: "Alimentation" }));
  await userEvent.click(screen.getByRole("button", { name: "Verrouiller" }));
  expect(power).toHaveBeenLastCalledWith("lock");
});

it("volume, muet et Bluetooth relus puis envoyés", async () => {
  setup(false);
  const vol = vi.spyOn(pcIpc, "setVolume").mockResolvedValue();
  const mute = vi.spyOn(pcIpc, "setMute").mockResolvedValue();
  const bt = vi.spyOn(pcIpc, "setBluetooth").mockResolvedValue();
  const slider = await screen.findByRole("slider", { name: "Volume" });
  expect(slider).toHaveProperty("value", "40");
  fireEvent.change(slider, { target: { value: "30" } });
  expect(vol).toHaveBeenCalledWith(30);
  await userEvent.click(screen.getByRole("button", { name: "Son : activé" }));
  expect(mute).toHaveBeenCalledWith(true);
  await userEvent.click(screen.getByRole("button", { name: "Bluetooth : désactivé" }));
  expect(bt).toHaveBeenCalledWith(true);
});

it("sans adaptateur, le Bluetooth est désactivé", async () => {
  setup(null);
  expect(await screen.findByRole("button", { name: "Bluetooth : indisponible" })).toHaveProperty("disabled", true);
});

it("son indisponible : raison au survol ; molette ±2 % sur le curseur", async () => {
  vi.spyOn(pcIpc, "state").mockResolvedValue({ volume: null, volume_error: "son : élément introuvable", bluetooth: null });
  vi.spyOn(pcIpc, "sound").mockResolvedValue({ volume: null, volume_error: "son : élément introuvable" });
  render(<QuickControls />);
  const slider = await screen.findByRole("slider", { name: "Volume" });
  await vi.waitFor(() => expect(slider.closest("[title]")?.getAttribute("title")).toBe("Son indisponible : son : élément introuvable"));
  cleanup();
  setup();
  vi.spyOn(pcIpc, "sound").mockResolvedValue({ volume: { percent: 40, muted: false }, output: "Casque" });
  const vol = vi.spyOn(pcIpc, "setVolume").mockResolvedValue();
  const s2 = await screen.findByRole("slider", { name: "Volume" });
  await vi.waitFor(() => expect(s2).toHaveProperty("value", "40"));
  fireEvent.wheel(s2, { deltaY: -100 });
  expect(vol).toHaveBeenLastCalledWith(42);
  await vi.waitFor(() => expect(s2).toHaveProperty("value", "42"));
  fireEvent.wheel(s2, { deltaY: 100 });
  await vi.waitFor(() => expect(vol).toHaveBeenLastCalledWith(40));
});

it("mélangeur : une ligne par application, curseur, et l'icône coupe/rétablit l'appli ou la sortie", async () => {
  setup();
  vi.spyOn(pcIpc, "sound").mockResolvedValue({ volume: { percent: 40, muted: false } });
  vi.spyOn(pcIpc, "apps").mockResolvedValue([{ key: "discord", name: "Discord", percent: 80, muted: false, active: true, icon: null }]);
  vi.spyOn(pcIpc, "outputs").mockResolvedValue([{ id: "x", name: "Casque", percent: 100, muted: false, default: true }]);
  const setApp = vi.spyOn(pcIpc, "setApp").mockResolvedValue();
  await userEvent.click(screen.getByRole("button", { name: "Mélangeur" }));
  const s = await screen.findByRole("slider", { name: "Volume de Discord" });
  fireEvent.change(s, { target: { value: "30" } });
  expect(setApp).toHaveBeenCalledWith("discord", 30, null);
  await userEvent.click(screen.getByRole("button", { name: "Couper Discord" }));
  await vi.waitFor(() => expect(setApp).toHaveBeenLastCalledWith("discord", null, true));
  const icon = screen.getByRole("button", { name: "Rétablir Discord" });
  expect(icon).toHaveAttribute("aria-pressed", "true");
  await userEvent.click(icon);
  expect(setApp).toHaveBeenLastCalledWith("discord", null, false);
  const setOut = vi.spyOn(pcIpc, "setOutput").mockResolvedValue();
  expect(screen.getByRole("slider", { name: "Volume de Casque" })).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Couper Casque" }));
  expect(setOut).toHaveBeenLastCalledWith("x", null, true);
});

it("batteries : pastilles nom et % seulement s'il y a un périphérique", async () => {
  vi.spyOn(pcIpc, "batteries").mockResolvedValue([]);
  setup();
  await screen.findByRole("slider", { name: "Volume" });
  expect(screen.queryByRole("list", { name: "Batteries" })).toBeNull();
  cleanup();
  vi.spyOn(pcIpc, "batteries").mockResolvedValue([{ name: "Manette Xbox 1", percent: 5, gamepad: true, approx: true }, { name: "LIFT", percent: 65, gamepad: false, approx: false }]);
  setup();
  expect(await screen.findByRole("listitem", { name: "Manette Xbox 1 : environ 5 %" })).toHaveClass("low");
  expect(screen.getByRole("listitem", { name: "LIFT : 65 %" })).toBeInTheDocument();
});

it("Wi-Fi basculé, sortie audio choisie, raccourcis vers les Paramètres", async () => {
  vi.spyOn(pcIpc, "sound").mockResolvedValue({ volume: { percent: 40, muted: false } });
  vi.spyOn(pcIpc, "state").mockResolvedValue({ volume: { percent: 40, muted: false }, bluetooth: false, wifi: true });
  vi.spyOn(pcIpc, "outputs").mockResolvedValue([
    { id: "a", name: "Haut-parleurs", percent: 50, muted: false, default: true },
    { id: "b", name: "Casque", percent: 50, muted: false, default: false },
  ]);
  const wifi = vi.spyOn(pcIpc, "setWifi").mockResolvedValue();
  const def = vi.spyOn(pcIpc, "setDefaultOutput").mockResolvedValue();
  const setting = vi.spyOn(pcIpc, "openSetting").mockResolvedValue();
  render(<QuickControls />);
  await userEvent.click(await screen.findByRole("button", { name: "Wi-Fi : activé" }));
  expect(wifi).toHaveBeenCalledWith(false);
  await userEvent.click(screen.getByRole("button", { name: "Sortie audio" }));
  await userEvent.click(await screen.findByRole("button", { name: "Casque" }));
  expect(def).toHaveBeenCalledWith("b");
  await userEvent.click(screen.getByRole("button", { name: "Éclairage nocturne (Paramètres)" }));
  expect(setting).toHaveBeenCalledWith("nightlight");
});

it("ordre et visibilité des icônes viennent des réglages", () => {
  const ids = ["power", "wifi", "bluetooth", "zzz", "wifi"];
  const o = orderHeader(ids.map((id) => ({ id, visible: id !== "bluetooth" })));
  expect(o.map((i) => i.id).slice(0, 3)).toEqual(["power", "wifi", "bluetooth"]); // inconnu et doublon retirés
  expect(o).toHaveLength(HEADER_IDS.length); // manquants ajoutés
  expect(o.find((i) => i.id === "sound")?.visible).toBe(true);
});
