import { it, expect } from "vitest";
import { DIRECT, FUNCTIONS, HELP, applySugg, suggest } from "./catalog";
import { calc, convertUnits } from "./calc";
import { parseCommand } from "./commands";

const labels = (t: string, c?: number) => suggest(t, c).items.map((s) => s.key);

it("pas de dérive : chaque fonction (et alias) du catalogue est évaluée par calc", () => {
  for (const f of FUNCTIONS) for (const n of [f.name, ...f.aliases]) {
    expect(calc(f.ex.replace(f.name, n)), `${n} dans ${f.ex}`).not.toBeNull();
  }
});

it("pas de dérive : chaque commande directe (et alias) est comprise par parseCommand", () => {
  for (const d of DIRECT) for (const n of [d.key, ...d.aliases]) {
    expect(d.ex.split(" ")[0]).toBe(d.key);
    expect(parseCommand(d.ex.replace(d.key, n)), n).not.toBeNull();
  }
});

it("pas de dérive : les exemples cliquables de l'aide sont évalués", () => {
  for (const g of HELP) for (const it2 of g.items) {
    if (it2.check === "calc") expect(convertUnits(it2.ex!) ?? calc(it2.ex!), it2.ex).not.toBeNull();
    if (it2.check === "cmd") expect(parseCommand(it2.ex!), it2.ex).not.toBeNull();
  }
});

it("fonctions : préfixe du dernier mot, insertion avec parenthèses et curseur entre elles", () => {
  expect(labels("moy")).toEqual(["moyenne"]);
  expect(labels("2 + rac")).toEqual(["sqrt"]);
  expect(labels("ecart")).toEqual(["ecartype"]);
  const s = suggest("3 * med").items[0];
  expect(applySugg("3 * med", 7, s)).toEqual({ text: "3 * mediane()", caret: 12 });
  expect(labels("sqrt")).toEqual(["sqrt"]);
});

it("commandes : mot-clé + espace, seulement en début de barre", () => {
  expect(labels("vol")).toEqual(["vol"]);
  expect(applySugg("blu", 3, suggest("blu").items[0])).toEqual({ text: "bluetooth ", caret: 10 });
  expect(labels("wif")).toEqual(["wifi"]);
  expect(labels("verr")).toEqual(["verrouiller"]);
  expect(labels("gest")).toEqual(["gestionnaire"]);
  expect(labels("veille")).toEqual([]); // déjà une commande complète
  expect(labels("ouvre mute")).toEqual([]);
});

it("pas de suggestion parasite", () => {
  expect(labels("spotify")).toEqual([]);
  expect(labels("s")).toEqual([]);
  expect(labels("10 min")).toEqual([]); // durée
  expect(labels("firefox")).toEqual([]);
  expect(labels("moy", 1)).toEqual([]); // curseur au milieu d'un mot
});

it("destinations après « → », « à », « sur », « vers »", () => {
  expect(labels("spotify → ")).toEqual(["gauche", "droite", "principal", "secondaire", "écran 2", "écran 3"]);
  expect(labels("spotify à dr")).toEqual(["droite"]);
  expect(labels("code sur éc")).toEqual(["écran 2", "écran 3"]);
  expect(applySugg("spotify → ", 10, suggest("spotify → ").items[0])).toEqual({ text: "spotify → gauche", caret: 16 });
  expect(labels("spotify → gauche")).toEqual([]);
});

it("rappel de syntaxe : curseur dans un appel non fermé", () => {
  expect(suggest("moyenne(12; ").reminder).toBe("moyenne(nombres séparés par ;) — ex. moyenne(12; 15; 9)");
  expect(suggest("2 * avg(1;").reminder).toContain("avg(");
  expect(suggest("moyenne(12; 15)").reminder).toBeNull();
  expect(suggest("(1 + 2").reminder).toBeNull();
  expect(suggest("moyenne(12; 15)", 8).reminder).toContain("moyenne(");
});
