import { it, expect } from "vitest";
import { parseCommand } from "./commands";

const a = (s: string) => parseCommand(s)?.action;

it("volume et muet", () => {
  expect(a("vol 30")).toEqual({ t: "volume", percent: 30 });
  expect(a("Volume à 45 %")).toEqual({ t: "volume", percent: 45 });
  expect(a("son 250")).toEqual({ t: "volume", percent: 100 });
  expect(parseCommand("vol 30")?.title).toBe("Régler le volume à 30 %");
  expect(a("mute")).toEqual({ t: "mute", muted: true });
  expect(a("unmute")).toEqual({ t: "mute", muted: false });
  for (const s of ["vol", "vol abc", "volume 30 minutes", "vol 3000"]) expect(a(s), s).toBeUndefined();
});

it("bluetooth", () => {
  expect(a("bt on")).toEqual({ t: "bluetooth", on: true });
  expect(a("Bluetooth OFF")).toEqual({ t: "bluetooth", on: false });
  expect(a("bluetooth désactive")).toEqual({ t: "bluetooth", on: false });
  expect(a("bluetooth casque")).toBeUndefined();
  expect(a("wifi off")).toEqual({ t: "wifi", on: false });
  expect(a("Wi-Fi on")).toEqual({ t: "wifi", on: true });
});

it("alimentation : veille, redémarrage, extinction demandent confirmation, pas le verrouillage", () => {
  expect(a("veille")).toEqual({ t: "power", action: "sleep" });
  expect(parseCommand("veille")?.confirm).toBeTruthy();
  expect(parseCommand("éteindre")?.confirm).toBeTruthy();
  expect(parseCommand("redémarrer")?.confirm).toBeTruthy();
  expect(parseCommand("verrouiller")?.confirm).toBeUndefined();
  expect(a("gestionnaire")).toEqual({ t: "taskmgr" });
  expect(a("veille prolongée")).toBeUndefined();
});

it("déplacer une appli vers un écran", () => {
  expect(a("vscode → gauche")).toEqual({ t: "move", app: "vscode", screen: "gauche" });
  expect(a("discord à droite")).toEqual({ t: "move", app: "discord", screen: "droite" });
  expect(a("Visual Studio Code -> principal")).toEqual({ t: "move", app: "Visual Studio Code", screen: "principal" });
  expect(a("spotify écran 2")).toEqual({ t: "move", app: "spotify", screen: "2" });
  expect(a("spotify sur l'écran de droite")).toBeUndefined(); // « de » non géré : pas de faux positif
  expect(a("spotify sur l'écran droite")).toEqual({ t: "move", app: "spotify", screen: "droite" });
  expect(parseCommand("discord à droite")?.title).toBe("Déplacer discord sur l'écran de droite");
  // Sans flèche ni préposition, un mot d'écran seul n'est pas une commande.
  for (const s of ["sortie gauche", "gauche", "écran 2", "spotify écran 0", "rapport"]) expect(a(s), s).toBeUndefined();
});
