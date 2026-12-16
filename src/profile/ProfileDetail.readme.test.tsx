import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands } from "../bindings";
import { aurora, ok, profile, renderDetail, stubDetail } from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(stubDetail);

test("a mod's README is the first tab, shown as text with links opening outside", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([
      {
        file: "Aurora/READ ME.txt",
        text: '<img src=x onerror="alert(1)"><script>alert(2)</script>\nSee https://pckf.com/aurora.',
        html: false,
        pdf: false,
        word: false,
      },
    ]),
  );
  const { container } = renderDetail();
  const tab = await screen.findByRole("tab", { name: "Readme" });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(screen.getAllByRole("tab")[0]).toBe(tab);
  expect(commands.modReadmes).toHaveBeenCalledWith("aurora-bliss");
  expect(screen.getByText("Aurora/READ ME.txt")).toBeInTheDocument();
  const panel = screen.getByRole("tabpanel");
  expect(panel).toHaveTextContent('<img src=x onerror="alert(1)"><script>alert(2)</script>');
  expect(container.querySelector("script, [onerror]")).toBeNull();
  await userEvent.click(within(panel).getByRole("button", { name: "https://pckf.com/aurora" }));
  expect(openUrl).toHaveBeenCalledWith("https://pckf.com/aurora");
});

test("other documents of a mod can be picked in the README tab", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([
      { file: "changes.txt", text: "v1.1: fixed a crash", html: false, pdf: false, word: false },
      {
        file: "Hints Sheet.txt",
        text: "The key is behind the wall",
        html: false,
        pdf: false,
        word: false,
      },
    ]),
  );
  renderDetail();
  const picker = await screen.findByRole("combobox", { name: "File:" });
  expect(picker).toHaveValue("changes.txt");
  const panel = screen.getByRole("tabpanel");
  expect(panel).toHaveTextContent("v1.1: fixed a crash");
  await userEvent.selectOptions(picker, "Hints Sheet.txt");
  expect(panel).toHaveTextContent("The key is behind the wall");
  expect(panel).not.toHaveTextContent("v1.1");
});

test("a web page of a mod opens in the browser instead of the app", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([{ file: "Files/README.HTM", text: "", html: true, pdf: false, word: false }]),
  );
  vi.mocked(commands.openModReadme).mockResolvedValue(ok(null));
  renderDetail();
  const panel = await screen.findByRole("tabpanel");
  expect(panel).toHaveTextContent("Files/README.HTM");
  expect(panel.querySelector("pre")).toBeNull();
  await userEvent.click(within(panel).getByRole("button", { name: "Open in browser" }));
  expect(commands.openModReadme).toHaveBeenCalledWith("aurora-bliss", "Files/README.HTM");
});

test("a PDF document of a mod opens in its app", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([{ file: "Manual.pdf", text: "", html: false, pdf: true, word: false }]),
  );
  vi.mocked(commands.openModReadme).mockResolvedValue(ok(null));
  renderDetail();
  const panel = await screen.findByRole("tabpanel");
  expect(panel).toHaveTextContent("PDF document");
  expect(panel.querySelector("pre")).toBeNull();
  await userEvent.click(within(panel).getByRole("button", { name: "Open in default app" }));
  expect(commands.openModReadme).toHaveBeenCalledWith("aurora-bliss", "Manual.pdf");
});

test("a Word document of a mod shows its text and opens in its app", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([
      { file: "keenstatic.doc", text: "World of Static", html: false, pdf: false, word: true },
      { file: "hints.doc", text: "", html: false, pdf: false, word: true },
    ]),
  );
  vi.mocked(commands.openModReadme).mockResolvedValue(ok(null));
  renderDetail();
  const panel = await screen.findByRole("tabpanel");
  expect(panel.querySelector("pre")).toHaveTextContent("World of Static");
  expect(panel).toHaveTextContent("Only its text is shown here");
  await userEvent.click(within(panel).getByRole("button", { name: "Open in default app" }));
  expect(commands.openModReadme).toHaveBeenCalledWith("aurora-bliss", "keenstatic.doc");
  await userEvent.selectOptions(screen.getByRole("combobox", { name: "File:" }), "hints.doc");
  expect(panel.querySelector("pre")).toBeNull();
  expect(panel).toHaveTextContent("BloogBase can't read");
});

test("without a README there is no README tab", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReadmes).mockResolvedValue(ok([]));
  renderDetail();
  expect(await screen.findByRole("tab", { name: /^Saves/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect(screen.queryByRole("tab", { name: "Readme" })).toBeNull();
});

test("a game without documents has no README tab", async () => {
  renderDetail();
  expect(await screen.findByRole("tab", { name: /^Saves/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  expect(commands.gameReadmes).toHaveBeenCalledWith("keen4-1");
  expect(commands.modReadmes).not.toHaveBeenCalled();
  expect(screen.queryByRole("tab", { name: "Readme" })).toBeNull();
});

test("a game's own documents are its README tab, web pages opening outside", async () => {
  vi.mocked(commands.gameReadmes).mockResolvedValue(
    ok([
      { file: "README.DOC", text: "Commander Keen 4", html: false, pdf: false, word: false },
      { file: "ORDER.HTM", text: "", html: true, pdf: false, word: false },
    ]),
  );
  vi.mocked(commands.openGameReadme).mockResolvedValue(ok(null));
  renderDetail();
  const tab = await screen.findByRole("tab", { name: "Readme" });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(screen.getByText(/sets up this game for you/)).toBeInTheDocument();
  const panel = screen.getByRole("tabpanel");
  expect(panel).toHaveTextContent("Commander Keen 4");
  await userEvent.selectOptions(
    within(panel).getByRole("combobox", { name: "File:" }),
    "ORDER.HTM",
  );
  await userEvent.click(within(panel).getByRole("button", { name: "Open in browser" }));
  expect(commands.openGameReadme).toHaveBeenCalledWith("keen4-1", "ORDER.HTM");
  expect(commands.modReadmes).not.toHaveBeenCalled();
});

test("a mod's README tab never shows its game's documents", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...profile, modId: "aurora-bliss", label: "Aurora Bliss" }]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  renderDetail();
  expect(await screen.findByRole("tab", { name: /^Saves/ })).toBeInTheDocument();
  expect(commands.gameReadmes).not.toHaveBeenCalled();
});

test("a mod still waiting for its game names no button to press above its README", async () => {
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([
      {
        ...profile,
        modId: "aurora-bliss",
        label: "Aurora Bliss",
        installId: null,
        missingGame: "Commander Keen 4 (v1.4 EGA)",
      },
    ]),
  );
  vi.mocked(commands.listMods).mockResolvedValue(ok([aurora]));
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([{ file: "README.TXT", text: "Run START.BAT", html: false, pdf: false, word: false }]),
  );
  renderDetail();
  expect(await screen.findByText(/Run START.BAT/)).toBeInTheDocument();
  expect(screen.queryByText(/just press/)).toBeNull();
});
