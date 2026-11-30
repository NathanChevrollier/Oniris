import { it, expect, vi } from "vitest";
import { calc, convertMoney, convertUnits, evaluate, loadHistory, parseMoney, pushHistory } from "./calc";

it("priorités, parenthèses, puissance et unaire", () => {
  expect(evaluate("(12+8)*3")).toBe(60);
  expect(evaluate("2+3*4")).toBe(14);
  expect(evaluate("2^10")).toBe(1024);
  expect(evaluate("2^3^2")).toBe(512); // associatif à droite
  expect(evaluate("-2^2")).toBe(-4);
  expect(evaluate("10-4-3")).toBe(3);
  expect(evaluate("7/3")).toBeCloseTo(2.3333333);
  expect(evaluate("3 × 4 ÷ 2")).toBe(6);
  expect(evaluate("1,5*2")).toBe(3);
});

it("pourcentages", () => {
  expect(evaluate("15% de 240")).toBe(36);
  expect(evaluate("15 % of 240 + 4")).toBe(40);
  expect(evaluate("240 + 15%")).toBe(276);
  expect(evaluate("240 - 50%")).toBe(120);
  expect(evaluate("50%")).toBe(0.5);
});

it("erreurs et tentatives d'injection : rien n'est évalué", () => {
  for (const s of ["", "2+", "(1+2", "1/0", "alert(1)", "2+constructor", "process.exit()", "1;2", "`1`", "Math.PI", "de 3", "2 3"]) {
    expect(evaluate(s), s).toBeNull();
  }
});

it("calc : seulement pour un vrai calcul, copie sans séparateur", () => {
  expect(calc("2^10")).toEqual({ title: "= 1 024", subtitle: "2^10 · Entrée pour copier", copy: "1024" });
  expect(calc("7/3")?.copy).toBe("2,33333333333");
  for (const s of ["42", "-5", "2026-11-14", "rapport", "facture 2026"]) expect(calc(s), s).toBeNull();
});

it("conversions d'unités", () => {
  expect(convertUnits("5 km en mi")?.copy).toBe("3,10686");
  expect(convertUnits("100 °F en °C")?.copy).toBe("37,7778");
  expect(convertUnits("0 c to f")?.copy).toBe("32");
  expect(convertUnits("2 Go en Mo")?.copy).toBe("2048");
  expect(convertUnits("90 min en h")?.copy).toBe("1,5");
  expect(convertUnits("10 kg en lb")?.copy).toBe("22,0462");
  expect(convertUnits("5 km en kg")).toBeNull(); // grandeurs différentes
  expect(convertUnits("30 € en $")).toBeNull();
});

it("devises : lecture de la demande et conversion avec de faux taux", () => {
  expect(parseMoney("30 € en $")).toEqual({ amount: 30, from: "EUR", to: "USD" });
  expect(parseMoney("$12 en EUR")).toEqual({ amount: 12, from: "USD", to: "EUR" });
  expect(parseMoney("100 chf to gbp")).toEqual({ amount: 100, from: "CHF", to: "GBP" });
  for (const s of ["5 km en mi", "30 abc en xyz", "30 € en €", "$12 € en EUR", "30 en $"]) expect(parseMoney(s), s).toBeNull();
  const rates = { EUR: 1, USD: 2, GBP: 0.5 };
  expect(convertMoney({ amount: 30, from: "EUR", to: "USD" }, rates)?.copy).toBe("60,00");
  expect(convertMoney({ amount: 10, from: "USD", to: "GBP" }, rates)?.copy).toBe("2,50");
  expect(convertMoney({ amount: 10, from: "USD", to: "JPY" }, rates)).toBeNull();
});

const t = (s: string) => calc(s)?.title;
const NB = " "; // séparateur de milliers fr-FR

it("nombres avec espaces, séparateurs de milliers, virgule ou point décimal", () => {
  expect(evaluate("1 000 000 × 3")).toBe(3_000_000);
  expect(evaluate("1 000 + 1 000")).toBe(2000);
  expect(evaluate("1 000,5 + 0.5")).toBe(1001);
  expect(evaluate(" 12  +  3 ")).toBe(15);
  expect(t("1 000 000 × 3")).toBe(`= 3${NB}000${NB}000`);
  expect(calc("1 000 000 × 3")?.copy).toBe("3000000");
  expect(evaluate("1 0000")).toBeNull(); // groupe de 4 chiffres : pas un séparateur
  expect(evaluate("06 12 34 56 78")).toBeNull(); // numéro de téléphone
});

it("suffixes k, M, Md et notation 1e6", () => {
  expect(evaluate("3k + 500")).toBe(3500);
  expect(evaluate("2,5M")).toBe(2_500_000);
  expect(evaluate("1,2 Md")).toBe(1_200_000_000);
  expect(evaluate("4 milliards / 2 millions")).toBe(2000);
  expect(evaluate("1e6 + 1")).toBe(1_000_001);
  expect(evaluate("2,5e-3 * 1000")).toBe(2.5);
  expect(t("1e6")).toBe(`= 1${NB}000${NB}000`);
  expect(t("3k")).toBe(`= 3${NB}000`);
});

it("grands nombres : entiers exacts au-delà de 2^53, notation scientifique sinon", () => {
  expect(calc("2^64")).toMatchObject({ title: `= 18${NB}446${NB}744${NB}073${NB}709${NB}551${NB}616`, copy: "18446744073709551616" });
  expect(calc("9007199254740993 + 2")?.copy).toBe("9007199254740995");
  expect(calc("123456789 × 987654321 × 1000")?.copy).toBe("121932631112635269000");
  expect(calc("99999999999 * 99999999999 - 1")?.copy).toBe("9999999999800000000000");
  expect(calc("10^50")).toMatchObject({ title: "= 1 × 10⁵⁰", copy: `1${"0".repeat(50)}` });
  expect(calc("2^0,5 * 1e20")).toMatchObject({ title: "= 1,414214 × 10²⁰", copy: "1,414214e20" });
  expect(calc("1 / 3e9")?.title).toBe("= 3,333333 × 10⁻¹⁰");
  expect(calc("2^10000")).toBeNull(); // hors d'échelle
  expect(calc("1,5 * 2")?.copy).toBe("3");
});

it("heures et durées", () => {
  expect(t("2h30 + 45min")).toBe("= 3 h 15");
  expect(t("14h - 9h30")).toBe("= 4 h 30");
  expect(t("3 × 1h20")).toBe("= 4 h");
  expect(t("1h05 + 2 h 10")).toBe("= 3 h 15");
  expect(t("45min + 10 min")).toBe("= 55 min");
  expect(t("1h20 / 3")).toBe("= 26 min 40 s");
  expect(t("2h30 en min")).toBe("= 150 min");
  expect(t("90 min en h")).toBe("= 1,5 h");
  expect(t("18:45 + 2h")).toBe("= 20:45");
  expect(t("23:30 + 1h45")).toBe("= 01:15"); // passe minuit
  expect(t("17:30 - 45 min")).toBe("= 16:45");
  expect(t("13:00 - 9:30")).toBe("= 3 h 30");
  expect(calc("18:45 + 2h")?.copy).toBe("20:45");
  for (const s of ["18:45 + 18:00", "18:45 × 2", "25:00 + 1h", "2h70 + 1h", "2h + 3"]) expect(calc(s), s).toBeNull();
});

it("unités dans les calculs", () => {
  expect(t("3 km + 500 m")).toBe("= 3,5 km");
  expect(t("500 m + 3 km")).toBe(`= 3${NB}500 m`);
  expect(calc("3 km + 500 m")?.copy).toBe("3,5");
  expect(t("2 kg × 3")).toBe("= 6 kg");
  expect(t("3 km / 500 m")).toBe("= 6");
  expect(t("3 km + 500 m en m")).toBe(`= 3${NB}500 m`);
  expect(t("1 Go + 512 Mo en Mo")).toBe(`= 1${NB}536 Mo`);
  expect(t("10 km en mi")).toBe("= 6,21371 mi");
  expect(convertUnits("1 000 m en km")?.copy).toBe("1");
  for (const s of ["3 km + 2 kg", "2 kg × 3 kg", "3 km + 500 m en kg", "3 pommes + 2"]) expect(calc(s), s).toBeNull();
});

it("fonctions sûres et pi", () => {
  expect(evaluate("sqrt(16) + abs(-2)")).toBe(6);
  expect(evaluate("√9 * 2")).toBe(6);
  expect(evaluate("round(2,567; 2)")).toBe(2.57);
  expect(evaluate("round(2.5)")).toBe(3);
  expect(evaluate("max(3; 7, 5)")).toBe(7);
  expect(evaluate("min(4; 2) + 1")).toBe(3);
  expect(evaluate("2 * pi")).toBeCloseTo(6.2832, 3);
  expect(evaluate("π")).toBeCloseTo(3.14159, 4);
  for (const s of ["sqrt", "max()", "round(1;2;3)", "sqrt(4 km)", "constructor(1)", "toString(1)", "__proto__", "valueOf(2)"]) {
    expect(evaluate(s), s).toBeNull();
  }
});

it("non-régression : valeurs seules, dates et textes ne sont pas des calculs", () => {
  for (const s of ["42", "-5", "1,5", "1 000 000", "2h30", "45 min", "18:45", "3 km", "2026-11-14", "12-05", "rapport", "facture 2026", "windows 11", "iphone 15 pro"]) {
    expect(calc(s), s).toBeNull();
  }
  expect(calc("5 constructor en toString")).toBeNull();
  expect(convertUnits("5 constructor en toString")).toBeNull();
  expect(calc("30 € en $")).toBeNull(); // laissé aux devises
  expect(t("50%")).toBe("= 0,5");
  expect(t("15% de 240")).toBe("= 36");
});

it("grands nombres des jeux : Sx, Sp, UVg…", () => {
  expect(calc("10sx + 1Sp")).toMatchObject({ title: "= 1,01 Sp", copy: "1,01Sp" });
  expect(evaluate("1 Qi")).toBe(1e18);
  expect(evaluate("2 B + 3 T")).toBe(3_002_000_000_000);
  expect(t("1 UVg * 1000")).toBe("= 1 DVg");
  expect(t("2,5 Sx / 5")).toBe("= 500 Qi");
  expect(t("999,99 Qa + 0,01 Qa")).toBe("= 1 Qi");
  expect(t("3 km + 500 m")).toBe(`= 3,5 km`); // les unités restent
});

it("statistiques : arguments séparés par « ; »", () => {
  expect(evaluate("somme(1;2;3;4)")).toBe(10);
  expect(evaluate("moyenne(2;4;9)")).toBe(5);
  expect(evaluate("moy(1;2)")).toBe(1.5);
  expect(evaluate("médiane(7;1;3)")).toBe(3);
  expect(evaluate("median(1;2;3;4)")).toBe(2.5);
  expect(evaluate("Q1(1;2;3;4;5)")).toBe(2);
  expect(evaluate("q3(1;2;3;4;5)")).toBe(4);
  expect(evaluate("sigma(2;4;4;4;5;5;7;9)")).toBe(2); // population
  expect(evaluate("σ(2;4;4;4;5;5;7;9)")).toBe(2);
  expect(evaluate("ecartype(2;4;4;4;5;5;7;9)")).toBeCloseTo(2.13809);
  expect(evaluate("moyenne(1+1;2*2)")).toBe(3);
  expect(evaluate("moyenne(1,5;2,5)")).toBe(2); // virgule = décimale
  expect(calc("moyenne(10;20)")?.copy).toBe("15");
  for (const s of ["moyenne()", "moyenne(1;", "ecartype(3)", "moyenne(3 km;2)"]) expect(evaluate(s), s).toBeNull();
});

it("Sx : fonction avec parenthèse, suffixe de jeu sinon", () => {
  expect(evaluate("Sx(1;3)")).toBeCloseTo(1.41421);
  expect(evaluate("10 Sx")).toBe(1e22);
  expect(evaluate("10sx + 1")).toBe(1e22 + 1);
  expect(evaluate("2 * Sx(1;3)")).toBeCloseTo(2.82843);
});

it("historique des calculs : 20 au plus, sans doublon, résiste à un stockage cassé", () => {
  const mem = new Map<string, string>();
  const ls = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v) };
  vi.stubGlobal("localStorage", ls);
  for (let i = 0; i < 25; i++) pushHistory({ q: `1+${i}`, title: `= ${1 + i}`, copy: String(1 + i) });
  pushHistory({ q: "1+24", title: "= 25", copy: "25" });
  const h = loadHistory();
  expect(h).toHaveLength(20);
  expect(h[0].q).toBe("1+24");
  expect(h.filter((e) => e.q === "1+24")).toHaveLength(1);
  mem.set("oniris.calcHistory", "pas du json");
  expect(loadHistory()).toEqual([]);
  vi.stubGlobal("localStorage", { getItem: () => { throw new Error("bloqué"); }, setItem: () => { throw new Error("bloqué"); } });
  expect(loadHistory()).toEqual([]);
  expect(() => pushHistory({ q: "1+1", title: "= 2", copy: "2" })).not.toThrow();
  vi.unstubAllGlobals();
});
