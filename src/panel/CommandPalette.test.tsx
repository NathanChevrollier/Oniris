import { render, screen, cleanup, act, fireEvent, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { it, expect, vi, afterEach, beforeEach } from "vitest";
import { CommandPalette, highlight, iconIpc, paletteIpc, parseQuery, searchIpc, shortPath, type Hit, type SearchResult } from "./CommandPalette";
import { Panel } from "./Panel";
import { usePanelStore } from "./store";
import { ipc, invoke } from "../lib/ipc";
import { timersIpc } from "../modules/timers/api";
import { favoritesIpc } from "../modules/favorites/api";
import { irisIpc } from "../modules/iris/api";
import { useIris } from "../modules/iris/store";
import { DEFAULT_SETTINGS } from "../lib/settings";

// Comme dans Panel.test : « dans Tauri », `invoke` ne répond jamais (les cartes restent vides).
vi.mock("../lib/ipc", async (orig) => ({
  ...(await orig<typeof import("../lib/ipc")>()),
  isTauri: true,
  invoke: vi.fn(() => new Promise(() => {})),
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

const ok = { Done: { action_id: 1, output: {} } };
const hit = (kind: Hit["item"]["kind"], key: string, title: string, subtitle = ""): Hit => ({ item: { kind, key, title, subtitle }, score: 1 });
const HITS: Hit[] = [
  hit("file", "C:\\u\\docs\\rapport.pdf", "rapport.pdf", "C:\\u\\docs"),
  hit("app", "C:\\m\\Rapports.lnk", "Rapports", "Application"),
  hit("dir", "C:\\u\\rapports", "rapports", "C:\\u"),
];
/** `search_query` qui répond tout de suite avec `hits` et le bon numéro de requête. */
const answer = (hits: Hit[] = HITS) =>
  vi.spyOn(searchIpc, "query").mockImplementation((_q, _s, req) => Promise.resolve({ req, hits, indexing: false }));

beforeEach(() => { usePanelStore.setState({ open: true, pending: [] }); useIris.setState({ turn: 0, floor: 0, state: "idle", user: "", segments: [], error: null, toolsUsed: [], pending: [], brain: null }); });
afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.mocked(invoke).mockClear(); });

const bar = () => screen.getByRole("combobox", { name: "Commande" });
const selected = () => screen.getAllByRole("option").find((o) => o.getAttribute("aria-selected") === "true");
/** Résultats de la recherche, sans la ligne « Rechercher sur le web » ajoutée en dernier. */
const results = () => screen.getAllByRole("option").filter((o) => !o.classList.contains("k-web"));
const findResult = async () => { await screen.findAllByRole("option"); const r = results(); expect(r).toHaveLength(1); return r[0]; };

it("aucune recherche à l'ouverture : seulement à la frappe", async () => {
  const q = answer();
  render(<CommandPalette />);
  expect(bar()).toHaveFocus();
  expect(q).not.toHaveBeenCalled();
  await userEvent.type(bar(), "r");
  expect(q).toHaveBeenCalledWith("r", null, expect.any(Number));
});

it("navigation au clavier : ↑/↓ bornés, Entrée ouvre, Ctrl+Entrée ouvre le dossier parent", async () => {
  answer();
  const open = vi.spyOn(searchIpc, "open").mockResolvedValue("done");
  render(<CommandPalette />);
  await userEvent.type(bar(), "rapport");
  expect(await screen.findAllByRole("option")).toHaveLength(4);
  expect(selected()).toHaveTextContent("rapport.pdf");
  expect(bar()).toHaveAttribute("aria-activedescendant", selected()!.id);
  await userEvent.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}");
  expect(selected()).toHaveTextContent("Rechercher « rapport » sur Google"); // borné en bas : la ligne web
  await userEvent.keyboard("{ArrowUp}");
  expect(selected()).toHaveTextContent("rapports");
  expect(selected()).not.toHaveTextContent("Application");
  await userEvent.keyboard("{ArrowUp}");
  expect(selected()).toHaveTextContent("Rapports");
  await userEvent.keyboard("{Enter}");
  expect(open).toHaveBeenCalledWith("app", "C:\\m\\Rapports.lnk");
  await userEvent.type(bar(), "rapport");
  await screen.findAllByRole("option");
  await userEvent.keyboard("{Control>}{Enter}{/Control}");
  expect(open).toHaveBeenLastCalledWith("dir", "C:\\u\\docs");
});

it("projet : Entrée ouvre le dossier, Ctrl+Entrée reprend avec Claude", async () => {
  answer([hit("project", "C:\\p\\Oniris", "Oniris", "Task 8")]);
  const open = vi.spyOn(searchIpc, "open").mockResolvedValue("done");
  const resume = vi.spyOn(searchIpc, "resume").mockResolvedValue("Lance Claude manuellement : claude --continue");
  render(<CommandPalette />);
  await userEvent.type(bar(), "oni");
  await screen.findAllByRole("option");
  expect(screen.getByText(/reprendre avec Claude/)).toBeInTheDocument();
  await userEvent.keyboard("{Control>}{Enter}{/Control}");
  expect(resume).toHaveBeenCalledWith("C:\\p\\Oniris", "normal");
  expect(open).not.toHaveBeenCalled();
  await act(async () => {});
  expect(screen.getByRole("status")).toHaveTextContent("Lance Claude manuellement : claude --continue");
  await userEvent.keyboard("{Enter}");
  expect(open).toHaveBeenCalledWith("project", "C:\\p\\Oniris");
});

it("les réponses périmées sont ignorées", async () => {
  const pending: ((r: SearchResult) => void)[] = [];
  const reqs: number[] = [];
  vi.spyOn(searchIpc, "query").mockImplementation((_q, _s, req) => { reqs.push(req); return new Promise((res) => pending.push(res)); });
  render(<CommandPalette />);
  await userEvent.type(bar(), "ra", { skipClick: true }); // un clic dans la barre vide chargerait les récents
  expect(reqs).toHaveLength(2);
  expect(reqs[1]).toBeGreaterThan(reqs[0]);
  await act(async () => pending[1]({ req: reqs[1], hits: [HITS[1]], indexing: false }));
  await act(async () => pending[0]({ req: reqs[0], hits: [HITS[0], HITS[2]], indexing: false }));
  expect(results()).toHaveLength(1);
  expect(selected()).toHaveTextContent("Rapports");
});

it("les préfixes de portée sont transmis", async () => {
  const q = answer();
  render(<CommandPalette />);
  for (const [text, scope] of [["p oni", "project"], ["f oni", "file"], ["a oni", "app"], ["b oni", "favorite"], ["n oni", "note"]]) {
    fireEvent.change(bar(), { target: { value: text } });
    expect(q).toHaveBeenLastCalledWith("oni", scope, expect.any(Number));
  }
  expect(parseQuery("pain")).toEqual({ q: "pain", scope: null });
  expect(parseQuery("/minuteur 10 min")).toEqual({ q: "minuteur 10 min", scope: "command" });
});

it("/minuteur 10 min appelle timers.start(\"10 min\") sans recherche côté Rust", async () => {
  const q = answer();
  const start = vi.spyOn(timersIpc, "start").mockResolvedValue(ok);
  vi.spyOn(searchIpc, "open").mockResolvedValue("command");
  render(<CommandPalette />);
  await userEvent.type(bar(), "/minuteur 10 min", { skipClick: true });
  expect(q).not.toHaveBeenCalled();
  expect(screen.getByRole("option")).toHaveTextContent("/minuteur");
  await userEvent.keyboard("{Enter}");
  expect(start).toHaveBeenCalledWith("10 min");
  expect(bar()).toHaveValue("");
});

it("/minu + Entrée complète la commande qui attend un argument", async () => {
  render(<CommandPalette />);
  await userEvent.type(bar(), "/minu{Enter}");
  expect(bar()).toHaveValue("/minuteur ");
});

it("Ctrl+P dans le panneau donne le focus à la barre avec « p »", async () => {
  const q = answer([]);
  render(<CommandPalette />);
  act(() => bar().blur());
  await userEvent.keyboard("{Control>}p{/Control}");
  expect(bar()).toHaveFocus();
  expect(bar()).toHaveValue("p ");
  expect(q).toHaveBeenLastCalledWith("", "project", expect.any(Number));
});

it("Échap vide le champ, puis ferme le panneau", async () => {
  answer();
  const close = vi.spyOn(ipc, "panelClose").mockResolvedValue();
  render(<Panel />);
  await userEvent.type(bar(), "rapport");
  await screen.findAllByRole("option");
  await userEvent.keyboard("{Escape}");
  expect(bar()).toHaveValue("");
  expect(screen.queryByRole("option")).toBeNull();
  expect(close).not.toHaveBeenCalled();
  await userEvent.keyboard("{Escape}");
  expect(close).toHaveBeenCalledOnce();
});

it("texte libre sans résultat : Entrée interroge IRIS, Ctrl+Maj+Entrée force Claude", async () => {
  answer([]);
  const ask = vi.spyOn(irisIpc, "ask").mockResolvedValue(1);
  render(<CommandPalette />);
  await userEvent.type(bar(), "mets ma playlist");
  await act(async () => {});
  await userEvent.keyboard("{Enter}");
  expect(ask).toHaveBeenCalledWith("mets ma playlist", false, false);
  expect(bar()).toHaveValue("");
  expect(useIris.getState()).toMatchObject({ user: "mets ma playlist", state: "thinking" });
  await userEvent.type(bar(), "résume", { skipClick: true });
  await act(async () => {});
  await userEvent.keyboard("{Control>}{Shift>}{Enter}{/Shift}{/Control}");
  expect(ask).toHaveBeenLastCalledWith("résume", true, false);
});

it("Entrée sur un résultat sélectionné l'ouvre sans solliciter IRIS", async () => {
  answer();
  const ask = vi.spyOn(irisIpc, "ask").mockResolvedValue(1);
  const open = vi.spyOn(searchIpc, "open").mockResolvedValue("done");
  render(<CommandPalette />);
  await userEvent.type(bar(), "rapport");
  await screen.findAllByRole("option");
  await userEvent.keyboard("{Enter}");
  expect(open).toHaveBeenCalledWith("file", "C:\\u\\docs\\rapport.pdf");
  expect(ask).not.toHaveBeenCalled();
});

it("Maj+Entrée seul n'interroge pas IRIS : il ouvre le résultat ; Ctrl+Entrée sur une commande l'exécute", async () => {
  answer();
  const ask = vi.spyOn(irisIpc, "ask").mockResolvedValue(1);
  const open = vi.spyOn(searchIpc, "open").mockResolvedValue("done");
  render(<CommandPalette />);
  await userEvent.type(bar(), "rapport");
  await screen.findAllByRole("option");
  await userEvent.keyboard("{Shift>}{Enter}{/Shift}");
  expect(open).toHaveBeenCalledWith("file", "C:\\u\\docs\\rapport.pdf");
  expect(ask).not.toHaveBeenCalled();
  const start = vi.spyOn(timersIpc, "focus").mockResolvedValue(ok as never);
  await userEvent.type(bar(), "/focus");
  await userEvent.keyboard("{Control>}{Enter}{/Control}");
  expect(start).toHaveBeenCalled();
  expect(ask).not.toHaveBeenCalled();
});

it("le bouton Claude force Claude", async () => {
  answer([]);
  const ask = vi.spyOn(irisIpc, "ask").mockResolvedValue(1);
  render(<CommandPalette />);
  await userEvent.type(bar(), "résume mes mails");
  await userEvent.click(screen.getByRole("button", { name: "Claude" }));
  expect(ask).toHaveBeenCalledWith("résume mes mails", true, false);
});

it("Échap pendant un tour l'annule sans fermer le panneau", async () => {
  answer([]);
  const close = vi.spyOn(ipc, "panelClose").mockResolvedValue(undefined);
  vi.spyOn(irisIpc, "ask").mockResolvedValue(7);
  const cancel = vi.spyOn(irisIpc, "cancel").mockResolvedValue(undefined);
  render(<Panel />);
  await userEvent.type(bar(), "bonjour");
  await act(async () => {});
  await userEvent.keyboard("{Enter}");
  await act(async () => {});
  await userEvent.keyboard("{Escape}");
  await act(async () => {});
  expect(cancel).toHaveBeenCalledWith(7);
  expect(close).not.toHaveBeenCalled();
  expect(useIris.getState()).toMatchObject({ user: "", state: "idle" });
});

it("un exécutable en attente de confirmation : barre vidée, sans erreur", async () => {
  answer([hit("file", "C:\\u\\setup.exe", "setup.exe", "C:\\u")]);
  vi.spyOn(searchIpc, "open").mockResolvedValue("pending");
  render(<CommandPalette />);
  await userEvent.type(bar(), "setup");
  await findResult();
  await userEvent.keyboard("{Enter}");
  expect(bar()).toHaveValue("");
  expect(screen.getByRole("alert")).toBeEmptyDOMElement();
});

it("surlignage fidèle : sous-chaîne, sinon mot par mot, sinon rien ; chemin raccourci", () => {
  expect(highlight("Réunion client jeudi", "oni")).toEqual([]); // sous-séquence éparpillée : aucune marque
  expect(highlight("rapport.pdf", "rpdf")).toEqual([]);
  expect(highlight("Oniris", "ONI")).toEqual([0, 1, 2]);
  expect(highlight("todo-oni", "oni")).toEqual([5, 6, 7]);
  expect(highlight("plan-01-fondations.md", "plan fond")).toEqual([0, 1, 2, 3, 8, 9, 10, 11]);
  expect(highlight("fondations plan", "plan fond")).toEqual([0, 1, 2, 3, 11, 12, 13, 14]);
  expect(highlight("plan-01", "plan !old")).toEqual([0, 1, 2, 3]); // mots négatifs ignorés
  expect(highlight("plan-01", "plan zzz")).toEqual([]); // un mot absent : rien
  expect(highlight("Météo", "meteo")).toEqual([0, 1, 2, 3, 4]);
  // Accents décomposés (NFD) : indices sur la chaîne d'origine, marques combinantes incluses.
  expect(highlight("Météo", "météo")).toEqual([0, 1, 2, 3, 4, 5, 6]);
  expect(highlight("xét", "e")).toEqual([1, 2]);
  expect(shortPath("C:\\Users\\natha\\Desktop\\Utilitaires\\Projets\\Oniris\\docs")).toBe("…\\Projets\\Oniris\\docs");
  expect(shortPath("C:\\u\\docs")).toBe("C:\\u\\docs");
});

it("récents : chargés au premier geste dans la barre vide (clic ou ↓), jamais à l'ouverture", async () => {
  const q = answer();
  render(<CommandPalette />);
  expect(q).not.toHaveBeenCalled();
  await userEvent.keyboard("{ArrowDown}");
  expect(q).toHaveBeenCalledWith("", null, expect.any(Number));
  // L'appli passe dans la rangée « Applis fréquentes » ; fichier et dossier restent dans les récents.
  expect(await screen.findAllByRole("option")).toHaveLength(2);
  expect(screen.getByRole("group", { name: "Applis fréquentes" })).toHaveTextContent("Rapports");
  expect(screen.getByText("Récents")).toBeInTheDocument();
});

it("applis fréquentes : un clic lance l'appli ; dès la frappe, la rangée disparaît", async () => {
  answer([hit("app", "C:\\m\\Discord.lnk", "Discord", "Application"), hit("file", "C:\\u\\a.txt", "a.txt", "C:\\u")]);
  const open = vi.spyOn(searchIpc, "open").mockResolvedValue("done");
  render(<CommandPalette />);
  await userEvent.keyboard("{ArrowDown}");
  await userEvent.click(await screen.findByRole("button", { name: "Discord" }));
  expect(open).toHaveBeenCalledWith("app", "C:\\m\\Discord.lnk");
  await userEvent.type(bar(), "d", { skipClick: true });
  await screen.findAllByRole("option");
  expect(screen.queryByRole("group", { name: "Applis fréquentes" })).toBeNull();
  expect(results()[0]).toHaveTextContent("Discord");
});

it("un favori est présenté comme « Site favori », avec l'icône du site", async () => {
  answer([hit("favorite", "4", "Nexus", "nexus.example.com")]);
  vi.spyOn(favoritesIpc, "list").mockResolvedValue([{ id: 4, title: "Nexus", url: "https://nexus.example.com", category: null, position: 0, icon: "data:image/png;base64,FAV" }]);
  render(<CommandPalette />);
  await userEvent.type(bar(), "nex", { skipClick: true });
  const opt = await findResult();
  expect(opt).toHaveTextContent("Site favori");
  await waitFor(() => expect(opt.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,FAV"));
});

it("une correspondance dans le sous-titre seulement y est surlignée", async () => {
  answer([hit("note", "2", "Réunion client jeudi", "Préparer la démo Oniris")]);
  render(<CommandPalette />);
  await userEvent.type(bar(), "oni", { skipClick: true });
  const opt = await findResult();
  expect(opt.querySelector(".pal-title mark")).toBeNull();
  expect([...opt.querySelectorAll(".pal-sub mark")].map((m) => m.textContent).join("")).toBe("Oni");
});

it("une Entrée en attente est oubliée si l'utilisateur retape avant la réponse", async () => {
  const pending: ((r: SearchResult) => void)[] = [];
  const reqs: number[] = [];
  vi.spyOn(searchIpc, "query").mockImplementation((_q, _s, req) => { reqs.push(req); return new Promise((res) => pending.push(res)); });
  const open = vi.spyOn(searchIpc, "open").mockResolvedValue("done");
  render(<CommandPalette />);
  await userEvent.type(bar(), "r{Enter}a", { skipClick: true });
  await act(async () => pending[1]({ req: reqs[1], hits: HITS, indexing: false }));
  expect(open).not.toHaveBeenCalled();
  expect(results()).toHaveLength(3);
});

it("la fenêtre de résultats n'est montée que s'il y a quelque chose à montrer", async () => {
  answer([hit("note", "2", "Réunion", "x")]);
  const { container } = render(<CommandPalette />);
  expect(container.querySelector(".pal-pop")).toBeNull();
  await userEvent.type(bar(), "reu", { skipClick: true });
  await findResult();
  expect(container.querySelector(".pal-pop")).not.toBeNull();
  await userEvent.keyboard("{Escape}");
  expect(container.querySelector(".pal-pop")).toBeNull();
});

it("zones d'annonce (status, alert) toujours montées : seul leur contenu change", async () => {
  answer([]);
  render(<CommandPalette />);
  const status = screen.getByRole("status");
  const alert = screen.getByRole("alert");
  expect(status).toBeEmptyDOMElement();
  expect(alert).toBeEmptyDOMElement();
  await userEvent.type(bar(), "/zzz", { skipClick: true });
  await act(async () => {});
  await userEvent.keyboard("{Enter}");
  expect(screen.getByRole("status")).toBe(status);
  expect(status).toHaveTextContent("Commande inconnue");
  expect(screen.getByRole("alert")).toBe(alert);
});

it("calcul tapé : résultat en tête, Entrée le copie sans interroger IRIS", async () => {
  answer();
  const write = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText: write } });
  const ask = vi.spyOn(irisIpc, "ask").mockResolvedValue(1);
  const rates = vi.spyOn(paletteIpc, "rates");
  render(<CommandPalette />);
  await userEvent.type(bar(), "15% de 240", { skipClick: true });
  await screen.findAllByRole("option");
  const opts = screen.getAllByRole("option");
  expect(opts[0]).toHaveTextContent("= 36");
  expect(opts[opts.length - 1]).toHaveTextContent("Rechercher « 15% de 240 » sur Google");
  await userEvent.keyboard("{Enter}");
  expect(write).toHaveBeenCalledWith("36");
  expect(ask).not.toHaveBeenCalled();
  expect(rates).not.toHaveBeenCalled(); // pas une devise : aucun taux demandé
  await act(async () => {});
  expect(screen.getByRole("status")).toHaveTextContent("36 copié");
  vi.unstubAllGlobals();
});

it("devise : taux demandés une fois (faux taux, aucun réseau), résultat en tête", async () => {
  answer([]);
  const rates = vi.spyOn(paletteIpc, "rates").mockResolvedValue({ EUR: 1, USD: 2 });
  render(<CommandPalette />);
  await userEvent.type(bar(), "30 € en $", { skipClick: true });
  expect(await screen.findByText(/60,00/)).toBeInTheDocument();
  expect(screen.getAllByRole("option")[0]).toHaveTextContent("taux BCE");
  expect(rates).toHaveBeenCalledOnce();
});

it("recherche web : toujours en dernier, envoyée seulement au clic", async () => {
  answer([]);
  const web = vi.spyOn(paletteIpc, "webSearch").mockResolvedValue();
  const ask = vi.spyOn(irisIpc, "ask").mockResolvedValue(1);
  render(<CommandPalette />);
  await userEvent.type(bar(), "météo lyon", { skipClick: true });
  const row = await screen.findByRole("option");
  expect(row).toHaveTextContent("Rechercher « météo lyon » sur Google");
  expect(web).not.toHaveBeenCalled();
  await userEvent.click(row);
  expect(web).toHaveBeenCalledWith("météo lyon");
  expect(ask).not.toHaveBeenCalled();
  // Préfixe de portée ou commande : pas de ligne web.
  fireEvent.change(bar(), { target: { value: "/note" } });
  expect(screen.queryByText(/Rechercher «/)).toBeNull();
});

it("vraies icônes chargées après l'affichage, une demande par appli ou par extension ; libellé de la sorte", async () => {
  // Clés neuves : le cache des icônes vit pour toute la page (les autres tests laissent des demandes sans réponse).
  answer([hit("file", "D:/u/rapport.odt", "rapport.odt", "D:/u"), hit("app", "D:/m/Outil.lnk", "Outil", "Application"),
    hit("dir", "D:/u/rapports", "rapports", "D:/u"), hit("file", "D:/u/autre.odt", "autre.odt", "D:/u")]);
  const get = vi.spyOn(iconIpc, "get").mockImplementation((kind) =>
    Promise.resolve(kind === "app" ? { png: "data:image/png;base64,AAAA", type_name: null } : { png: null, type_name: "Texte OpenDocument" }));
  render(<CommandPalette />);
  await userEvent.type(bar(), "rapport", { skipClick: true });
  await screen.findAllByRole("option");
  await act(async () => {});
  const [pdf, app, dir] = results();
  expect(app.querySelector("img")).toHaveAttribute("src", "data:image/png;base64,AAAA");
  expect(app).toHaveTextContent("Application");
  expect(pdf).toHaveTextContent("Texte OpenDocument");
  expect(dir.querySelector("img")).toBeNull();
  expect(dir).toHaveTextContent("Dossier");
  expect(get.mock.calls.filter(([k]) => k === "file")).toHaveLength(1); // deux .odt : une seule demande
  expect(get).not.toHaveBeenCalledWith("dir", expect.anything());
});

const chip = (name: string) => screen.getByRole("button", { name: new RegExp(`^${name}`) });

it("puces : bascule, plusieurs types, seulement-celle-ci, effacement", async () => {
  const q = answer();
  render(<CommandPalette />);
  expect(screen.getByRole("group", { name: "Filtrer par type" })).toBeInTheDocument();
  expect(chip("Applis")).toHaveAttribute("aria-pressed", "false");
  await userEvent.type(bar(), "rapport");
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number)); // aucune cochée = tout
  await userEvent.click(chip("Applis"));
  expect(chip("Applis")).toHaveAttribute("aria-pressed", "true");
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number), ["app"]);
  await userEvent.click(chip("Fichiers"));
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number), ["app", "file", "dir"]);
  await userEvent.click(chip("Applis")); // décochée
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number), ["file", "dir"]);
  fireEvent.click(chip("Notes"), { altKey: true });
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number), ["note"]);
  expect(chip("Fichiers")).toHaveAttribute("aria-pressed", "false");
  await userEvent.dblClick(chip("Projets"));
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number), ["project"]);
  expect(chip("Notes")).toHaveAttribute("aria-pressed", "false");
  expect(bar()).toHaveFocus(); // le clic ne vole pas le focus
});

it("puces : Ctrl+1..7 bascule, Ctrl+0 efface, vidées à la fermeture du panneau", async () => {
  const q = answer();
  render(<CommandPalette />);
  await userEvent.type(bar(), "rapport");
  await userEvent.keyboard("{Control>}1{/Control}");
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number), ["app"]);
  await userEvent.keyboard("{Control>}6{/Control}");
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number), ["app", "command", "routine"]);
  await userEvent.keyboard("{Control>}0{/Control}");
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number));
  await userEvent.keyboard("{Control>}2{/Control}");
  expect(chip("Fichiers")).toHaveAttribute("aria-pressed", "true");
  act(() => usePanelStore.setState({ open: false }));
  expect(chip("Fichiers")).toHaveAttribute("aria-pressed", "false");
});

it("puces : Web coché seul, pas de requête Rust et Entrée lance la recherche web", async () => {
  const q = answer();
  const web = vi.spyOn(paletteIpc, "webSearch").mockResolvedValue();
  render(<CommandPalette />);
  await userEvent.click(chip("Web"));
  await userEvent.type(bar(), "chats mignons");
  expect(q).not.toHaveBeenCalled();
  expect(screen.getAllByRole("option")).toHaveLength(1);
  await userEvent.keyboard("{Enter}");
  expect(web).toHaveBeenCalledWith("chats mignons");
});

it("réglage coupé : pas de puces, aucun filtre, Ctrl+1 sans effet", async () => {
  vi.spyOn(ipc, "getSettings").mockResolvedValue({ ...DEFAULT_SETTINGS, search_filters: false });
  const q = answer();
  render(<CommandPalette />);
  await waitFor(() => expect(screen.queryByRole("group", { name: "Filtrer par type" })).toBeNull());
  await userEvent.type(bar(), "rapport");
  await userEvent.keyboard("{Control>}1{/Control}");
  expect(q).toHaveBeenLastCalledWith("rapport", null, expect.any(Number));
});

it("commande directe : « vol 30 » en tête, Entrée règle le volume sans interroger IRIS", async () => {
  answer([]);
  vi.mocked(invoke).mockImplementation((c) => (c === "pc_set_volume" ? Promise.resolve() : new Promise(() => {})) as never);
  render(<CommandPalette />);
  await userEvent.type(bar(), "vol 30");
  expect((await screen.findAllByRole("option"))[0]).toHaveTextContent("Régler le volume à 30 %");
  await userEvent.keyboard("{Enter}");
  expect(invoke).toHaveBeenCalledWith("pc_set_volume", { percent: 30 });
  expect(await screen.findByRole("status")).toHaveTextContent("Volume à 30 %");
});

it("commande directe : la veille demande une seconde Entrée", async () => {
  answer([]);
  vi.mocked(invoke).mockImplementation((c) => (c === "pc_power" ? Promise.resolve() : new Promise(() => {})) as never);
  render(<CommandPalette />);
  await userEvent.type(bar(), "veille");
  await screen.findAllByRole("option");
  await userEvent.keyboard("{Enter}");
  expect(invoke).not.toHaveBeenCalledWith("pc_power", expect.anything());
  await userEvent.keyboard("{Enter}");
  expect(invoke).toHaveBeenCalledWith("pc_power", { action: "sleep" });
});

it("« = » seul : historique des calculs copiés", async () => {
  localStorage.clear();
  answer([]);
  Object.assign(navigator, { clipboard: { writeText: vi.fn(() => Promise.resolve()) } });
  render(<CommandPalette />);
  await userEvent.type(bar(), "12*3");
  await screen.findAllByRole("option");
  await userEvent.keyboard("{Enter}");
  await userEvent.clear(bar());
  await userEvent.type(bar(), "=");
  const rows = await screen.findAllByRole("option");
  expect(rows).toHaveLength(1);
  expect(rows[0]).toHaveTextContent("= 36");
  expect(rows[0]).toHaveTextContent("12*3");
  localStorage.clear();
});

it("suggestion : « moy » propose moyenne(), Tab l'insère avec le curseur entre les parenthèses", async () => {
  answer([]);
  render(<CommandPalette />);
  await userEvent.type(bar(), "moy", { skipClick: true });
  expect(screen.getByRole("group", { name: /Suggestions/ })).toHaveTextContent("moyenne(a; b; …)— moyenne d'une liste");
  await userEvent.keyboard("{Tab}");
  expect(bar()).toHaveValue("moyenne()");
  expect((bar() as HTMLInputElement).selectionStart).toBe(8);
  await userEvent.keyboard("12; ");
  expect(bar()).toHaveValue("moyenne(12; )");
  expect(screen.getByText(/moyenne\(nombres séparés par ;\) — ex\./)).toBeInTheDocument();
});

it("suggestion : « vol » + Tab ajoute un espace ; « spotify » ne propose rien ; Entrée garde son sens", async () => {
  answer([hit("app", "C:\\m\\Spotify.lnk", "Spotify", "Application")]);
  const open = vi.spyOn(searchIpc, "open").mockResolvedValue("done");
  render(<CommandPalette />);
  await userEvent.type(bar(), "spotify", { skipClick: true });
  await screen.findAllByRole("option");
  expect(screen.queryByRole("group", { name: /Suggestions/ })).toBeNull();
  await userEvent.keyboard("{Enter}");
  expect(open).toHaveBeenCalledWith("app", "C:\\m\\Spotify.lnk");
  await userEvent.type(bar(), "vol", { skipClick: true });
  expect(screen.getByRole("group", { name: /Suggestions/ })).toHaveTextContent("vol 30");
  await userEvent.keyboard("{Tab}");
  expect(bar()).toHaveValue("vol ");
});

it("suggestion : destinations après « → », Alt+↓ change, Tab complète", async () => {
  answer([]);
  render(<CommandPalette />);
  await userEvent.type(bar(), "spotify → ", { skipClick: true });
  expect(screen.getByRole("group", { name: /Suggestions/ })).toHaveTextContent("gauche");
  await userEvent.keyboard("{Alt>}{ArrowDown}{/Alt}{Tab}");
  expect(bar()).toHaveValue("spotify → droite");
});

it("« ? » seul : aide-mémoire ; un exemple cliquable remplit la barre", async () => {
  const q = answer();
  render(<CommandPalette />);
  await userEvent.type(bar(), "?", { skipClick: true });
  expect(q).not.toHaveBeenCalled();
  const help = screen.getByRole("region", { name: "Aide-mémoire" });
  expect(screen.getByRole("region", { name: "Raccourcis clavier" })).toBeInTheDocument();
  expect(screen.queryByRole("option")).toBeNull();
  await userEvent.keyboard("{Enter}");
  expect(bar()).toHaveValue("?");
  await userEvent.click(help.querySelector("button[title]")!);
  expect(bar()).toHaveValue("15% de 240");
  expect(screen.queryByRole("region", { name: "Aide-mémoire" })).toBeNull();
});

it("aperçu : Ctrl+Espace sur un fichier l'ouvre, Échap le ferme avant de vider la barre", async () => {
  answer([hit("file", "C:\\u\\docs\\rapport.pdf", "rapport.pdf", "C:\\u\\docs")]);
  render(<CommandPalette />);
  await userEvent.type(bar(), "rapport");
  await screen.findAllByRole("option");
  await userEvent.keyboard("{Control>} {/Control}");
  expect(screen.getByRole("region", { name: "Aperçu de rapport.pdf" })).toBeInTheDocument();
  expect(bar()).toHaveValue("rapport");
  await userEvent.keyboard("{Escape}");
  expect(screen.queryByRole("region")).toBeNull();
  expect(bar()).toHaveValue("rapport");
});
