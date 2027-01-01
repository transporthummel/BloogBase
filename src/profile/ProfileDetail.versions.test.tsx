import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { commands, type Game } from "../bindings";
import { setControlsShown } from "../preferences";
import { navigate } from "./ProfileDetail.mocks";
import { keen4, ok, pick, profile, renderDetail, shot, stubDetail } from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(stubDetail);

const demo = {
  ...profile,
  id: "keen4-3",
  installId: "keen4-3",
  versionId: "keen4-demo",
  sessionCount: 0,
  playSeconds: 0,
  lastPlayedAt: null,
  saveCount: 0,
};

const versionsGame: Game = {
  ...keen4,
  versions: [
    { id: "keen4-v14e", label: "v1.4 EGA", files: {}, shareware: false },
    { id: "keen4-v10e", label: "v1.0 EGA", files: {}, shareware: false },
    { id: "keen4-demo", label: "Special demo", files: {}, shareware: false, kind: "demo" },
  ],
  preferredVersions: ["keen4-v10e", "keen4-v14e", "keen4-demo"],
};

/** This page's: v1.4. The other release was played last, the demo never. */
const v14 = { ...profile, versionId: "keen4-v14e" };

const v10 = {
  ...profile,
  id: "keen4-2",
  installId: "keen4-2",
  versionId: "keen4-v10e",
  lastPlayedAt: 1_800_000_000,
  saveCount: 0,
};

function withVersions() {
  vi.mocked(commands.listGames).mockResolvedValue([versionsGame]);
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([v10, v14, demo]));
}

test("a game's versions are a tab after the saves, this page's first, each leading to its page", async () => {
  withVersions();
  renderDetail();
  const tab = await screen.findByRole("tab", { name: /Versions/ });
  // Few players need them often: the page opens on what it did before.
  expect(tab).toHaveAttribute("aria-selected", "false");
  const names = screen.getAllByRole("tab").map((x) => x.textContent);
  expect(names.indexOf(tab.textContent)).toBeGreaterThan(
    names.findIndex((n) => n?.startsWith("Saves")),
  );
  // The count leads there.
  await userEvent.click(screen.getByText("3 versions"));
  expect(tab).toHaveAttribute("aria-selected", "true");
  const rows = within(screen.getByRole("tabpanel")).getAllByRole("listitem");
  // This page's, the one played last (and recommended: ranked first in the
  // catalog's list), then the rest; what each is to the player in a line.
  expect(rows.map((r) => within(r).getByRole("heading").textContent)).toEqual([
    "v1.4 EGA",
    "v1.0 EGA",
    "Special demoDemo",
  ]);
  expect(within(rows[0]).getByText("This version")).toBeInTheDocument();
  expect(within(rows[1]).getByText("Played last · Recommended")).toBeInTheDocument();
  // The others link to their pages; this one is here.
  expect(within(rows[0]).getByText("v1.4 EGA").closest("a")).toBeNull();
  expect(within(rows[1]).getByText("v1.0 EGA").closest("a")).not.toBeNull();
  // Their covers too, for the mouse, and a button beside Play.
  expect(rows[0].querySelectorAll("a")).toHaveLength(0);
  expect(rows[1].querySelectorAll("a")).toHaveLength(3);
  expect(within(rows[1]).getByLabelText("Go to v1.0 EGA").tagName).toBe("A");
  expect(within(rows[0]).getByRole("button", { name: "v1.4 EGA: this version" })).toBeDisabled();
  expect(rows[2]).toHaveTextContent("Not played yet");
  // Demos and betas below a line.
  expect(rows[1].closest("ul")).not.toBe(rows[2].closest("ul"));
  expect(rows[2].closest("ul")!.previousElementSibling!.tagName).toBe("HR");
  // Each keeps its own saves, as the Saves tab says; the count leads there.
  await userEvent.click(within(rows[0]).getByRole("button", { name: "2 saved games" }));
  expect(screen.getByRole("tab", { name: /Saves/ })).toHaveAttribute("aria-selected", "true");
  expect(
    (await screen.findByRole("button", { name: "All versions" })).parentElement,
  ).toHaveTextContent(/^Saves of v1.4 EGA · All versions$/);
  await userEvent.click(screen.getByRole("button", { name: "All versions" }));
  expect(screen.getByRole("tab", { name: /Versions/ })).toHaveAttribute("aria-selected", "true");
});

test("the Versions tab marks shareware only beside a full version", async () => {
  const shareware = (all: boolean) => ({
    ...versionsGame,
    // The demo isn't shareware, whatever the releases are.
    versions: versionsGame.versions.map((v, i) => ({ ...v, shareware: i < 2 && (all || i === 0) })),
  });
  vi.mocked(commands.listGames).mockResolvedValue([shareware(true)]);
  vi.mocked(commands.listProfiles).mockResolvedValue(ok([v10, v14, demo]));
  const { unmount } = renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /Versions/ }));
  expect(within(screen.getByRole("tabpanel")).queryByText("Shareware")).not.toBeInTheDocument();
  unmount();

  vi.mocked(commands.listGames).mockResolvedValue([shareware(false)]);
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /Versions/ }));
  const rows = within(screen.getByRole("tabpanel")).getAllByRole("listitem");
  expect(within(rows[0]).getByText("Shareware")).toBeInTheDocument();
  expect(within(rows[1]).queryByText("Shareware")).not.toBeInTheDocument();
});

test("a version without saves names the versions that have some", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([versionsGame]);
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...v10, saveCount: 2 }, { ...v14, saveCount: 0 }, demo]),
  );
  vi.mocked(commands.listSaves).mockResolvedValue(ok([]));
  renderDetail();
  // The hero says so too: the library's card counts them in.
  const hero = (await screen.findByRole("heading", { level: 1 })).closest("article")!;
  expect((await within(hero).findByText("v1.0 EGA has 2 saved games")).tagName).toBe("A");
  await userEvent.click(await screen.findByRole("tab", { name: /Saves/ }));
  expect(await screen.findByText("No saved games yet")).toBeInTheDocument();
  expect(within(screen.getByRole("tabpanel")).getByText("v1.0 EGA has 2 saved games").tagName).toBe(
    "A",
  );
  // The demo has none.
  expect(screen.queryByText(/Special demo has/)).not.toBeInTheDocument();
});

test("the hero names a game's version as a line, like a variant, not as a badge", async () => {
  withVersions();
  renderDetail();
  const version = await screen.findByRole("button", { name: "v1.4 EGA" });
  expect(version.parentElement).toHaveTextContent(/^Version: v1.4 EGA$/);
  // No badge of it besides.
  expect(within(version.closest("article")!).getAllByText("v1.4 EGA")).toHaveLength(1);
  await userEvent.click(screen.getByRole("tab", { name: /Saves/ }));
  await userEvent.click(version);
  expect(screen.getByRole("tab", { name: /Versions/ })).toHaveAttribute("aria-selected", "true");
});

test("a game's screenshots are of all its versions, by version, each with its folder", async () => {
  withVersions();
  vi.mocked(commands.listScreenshots).mockImplementation(async (id) =>
    ok(
      id === "keen4-1"
        ? [shot("image0001.png", 1_700_000_000)]
        : id === "keen4-2"
          ? [
              {
                ...shot("image0001.png", 1_700_000_100),
                path: "/data/profiles/keen4-2/capture/image0001.png",
              },
            ]
          : [],
    ),
  );
  vi.mocked(commands.deleteScreenshot).mockResolvedValue(ok(null));
  vi.mocked(commands.openCaptureFolder).mockResolvedValue(ok(null));
  vi.mocked(openDialog).mockResolvedValue("C:/Keepers");
  vi.mocked(commands.copyCaptures).mockResolvedValue(
    ok({ files: 2, folders: ["C:/Keepers/a", "C:/Keepers/b"] }),
  );
  renderDetail();
  const tab = await screen.findByRole("tab", { name: /^Screenshots/ });
  await vi.waitFor(() => expect(tab).toHaveTextContent("Screenshots 2"));
  await userEvent.click(tab);
  // This page's version first; the demo has none.
  const groups = await screen.findAllByRole("region");
  expect(groups.map((g) => within(g).getByRole("heading").textContent)).toEqual([
    "v1.4 EGA",
    "v1.0 EGA",
  ]);
  await userEvent.click(within(groups[1]).getByRole("button", { name: "Open folder" }));
  expect(commands.openCaptureFolder).toHaveBeenCalledWith("keen4-2");

  const other = within(groups[1]).getByRole("button", { name: /^Screenshot from/ });
  expect(other).toHaveAccessibleName(/ · v1\.0 EGA$/);
  await userEvent.click(other);
  const dialog = screen.getByRole("dialog");
  expect(within(dialog).getByText("2 of 2")).toBeInTheDocument();
  expect(within(dialog).getByRole("img")).toHaveAttribute(
    "src",
    "asset:///data/profiles/keen4-2/capture/image0001.png",
  );
  await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
  await userEvent.click(within(dialog).getByRole("button", { name: "Really delete?" }));
  expect(commands.deleteScreenshot).toHaveBeenCalledWith("keen4-2", "image0001.png");

  // Each version into its own folder.
  await userEvent.click(screen.getByRole("button", { name: "Copy all to a folder…" }));
  expect(commands.copyCaptures).toHaveBeenCalledWith(
    ["keen4-1", "keen4-2", "keen4-3"],
    "screenshot",
    "C:/Keepers",
  );
  expect(
    await screen.findByText(/^Copied 2 files, into a folder per version, to:/),
  ).toHaveTextContent("C:/Keepers");
});

test("a game with one version has no Versions tab", async () => {
  renderDetail();
  await screen.findByRole("tab", { name: /Saves/ });
  expect(screen.queryByRole("tab", { name: /Versions/ })).not.toBeInTheDocument();
  expect(screen.queryByText(/versions$/)).not.toBeInTheDocument();
});

test("Play starts this page's version, the arrow another, whose page then opens", async () => {
  setControlsShown("galaxy");
  withVersions();
  vi.mocked(commands.launchProfile).mockResolvedValue(ok(null));
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Play" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("keen4-1", null, null, false, null, "en"),
  );
  expect(navigate).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "Other versions" }));
  const items = screen.getAllByRole("menuitem");
  expect(items.map((i) => i.textContent)).toEqual(["v1.0 EGA Recommended", "Special demo"]);
  await userEvent.click(items[1]);
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith(
      "keen4-3",
      null,
      null,
      false,
      null,
      "en",
    ),
  );
  await vi.waitFor(() =>
    expect(navigate).toHaveBeenCalledWith({
      to: "/profiles/$profileId",
      params: { profileId: "keen4-3" },
    }),
  );
});

test("removing a version names it and goes on to the version current then", async () => {
  vi.mocked(commands.listGames).mockResolvedValue([versionsGame]);
  // Three mods on this version: two fit another, one only this.
  const mod = (id: string) => ({ ...v14, id, modId: id, label: id });
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([v10, v14, demo, mod("a"), mod("b"), mod("c")]),
  );
  vi.mocked(commands.modsAfterRemoval).mockResolvedValue(
    ok([
      { profileId: "c", installId: null },
      { profileId: "a", installId: "keen4-2" },
      { profileId: "b", installId: "keen4-2" },
    ]),
  );
  vi.mocked(commands.removeGame).mockResolvedValue(ok(null));
  renderDetail();
  await pick("Remove…");
  const dialog = screen.getByRole("dialog", {
    name: `Remove ${keen4.title} (v1.4 EGA)?`,
  });
  // Where its mods go instead; nothing offers to remove them.
  expect(
    await within(dialog).findByText("2 mods play on v1.0 EGA afterwards."),
  ).toBeInTheDocument();
  expect(within(dialog).queryByRole("checkbox", { name: /Also remove/ })).not.toBeInTheDocument();
  // Those that won't start any more stand out, by name.
  expect(
    within(dialog).getByText(
      "1 mod won’t start afterwards until you add this version again. It fits no other.",
    ),
  ).toBeInTheDocument();
  await userEvent.click(within(dialog).getByText("Which?"));
  expect(within(dialog).getByText("c")).toBeVisible();
  expect(commands.modsAfterRemoval).toHaveBeenCalledWith("keen4-1");
  await userEvent.click(within(dialog).getByRole("button", { name: "Remove" }));
  expect(commands.removeGame).toHaveBeenCalledWith("keen4-1", true, false);
  await vi.waitFor(() =>
    expect(navigate).toHaveBeenCalledWith({
      to: "/profiles/$profileId",
      params: { profileId: "keen4-2" },
    }),
  );
});

test("a version without QuickSave leads to one that has it, never to a demo", async () => {
  withVersions();
  vi.mocked(commands.profileQuicksave).mockImplementation((id) =>
    Promise.resolve(ok(id === v14.id ? "otherVersion" : "patchable")),
  );
  renderDetail();
  const link = await screen.findByText("v1.0 EGA", { selector: "p a" });
  expect(link.closest("p")).toHaveTextContent(
    "Quicksave (F6/F9) doesn’t work in this version. It works in v1.0 EGA.",
  );
  expect(commands.profileQuicksave).not.toHaveBeenCalledWith(demo.id);
});

test("without another version that has QuickSave, the note leads nowhere", async () => {
  withVersions();
  vi.mocked(commands.profileQuicksave).mockResolvedValue(ok("otherVersion"));
  renderDetail();
  await vi.waitFor(() => expect(commands.profileQuicksave).toHaveBeenCalledWith(v10.id));
  expect(
    await screen.findByText("Quicksave (F6/F9) doesn’t work in this version."),
  ).toBeInTheDocument();
  expect(screen.queryByText(/It works in/)).toBeNull();
});

test("a version with neither one-button firing nor QuickSave says so in one line", async () => {
  withVersions();
  vi.mocked(commands.oneButtonFiring).mockResolvedValue(ok(true));
  const elsewhere = (id: string) =>
    Promise.resolve(ok(id === v14.id ? ("otherVersion" as const) : ("patchable" as const)));
  vi.mocked(commands.profileFiring).mockImplementation(elsewhere);
  vi.mocked(commands.profileQuicksave).mockImplementation(elsewhere);
  renderDetail();
  const link = await screen.findByText("v1.0 EGA", { selector: "p a" });
  expect(link.closest("p")).toHaveTextContent(
    "One-button firing and quicksave (F6/F9) don’t work in this version. Both work in v1.0 EGA.",
  );
  expect(screen.queryByText(/It works in/)).toBeNull();
});

test("one-button firing leads to a version that has it in the same words", async () => {
  withVersions();
  vi.mocked(commands.oneButtonFiring).mockResolvedValue(ok(true));
  vi.mocked(commands.profileFiring).mockImplementation((id) =>
    Promise.resolve(ok(id === v14.id ? "otherVersion" : "patchable")),
  );
  renderDetail();
  const link = await screen.findByText("v1.0 EGA", { selector: "p a" });
  expect(link.closest("p")).toHaveTextContent(
    "One-button firing doesn’t work in this version. It works in v1.0 EGA.",
  );
  expect(commands.profileFiring).not.toHaveBeenCalledWith(demo.id);
});
