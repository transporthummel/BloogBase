import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { commands } from "../bindings";
import { setControlsShown } from "../preferences";
import { ProfileDetail } from "./ProfilePage";
import { ok, profile, renderDetail, save, stubDetail, withWorlds } from "./ProfileDetail.fixtures";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ convertFileSrc: (p: string) => `asset://${p}` }));
vi.mock("@tanstack/react-router", async () => (await import("./ProfileDetail.mocks")).router);
vi.mock("@uiw/react-codemirror", async () => (await import("./ProfileDetail.mocks")).codeMirror);
vi.mock("../bindings", async () => (await import("./ProfileDetail.mocks")).bindings());

beforeEach(stubDetail);

function withVariants() {
  const variant = (id: string, name: string, de: string) => ({
    id,
    default: id === "hard",
    name,
    description: id === "easy" ? "Fewer enemies." : null,
    translations: { de: { name: de, description: null } },
    archive: null,
    root: null,
    recipe: null,
    copyToRoot: null,
    files: {},
    cover: null,
    fingerprint: null,
  });
  const hard = variant("hard", "Hard", "Schwer");
  const easy = variant("easy", "Easy", "Leicht");
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([
      {
        ...profile,
        modId: "clouds",
        label: "Clouds Unseen",
        variantCount: 2,
        activeVariant: easy,
        variantChosen: true,
        levelPack: false,
      },
    ]),
  );
  vi.mocked(commands.listVariants).mockResolvedValue(
    ok({
      variants: [
        { variant: hard, active: false, saves: 1, lastPlayedAt: null },
        { variant: easy, active: true, saves: 2, lastPlayedAt: 1_700_000_000 },
      ],
      active: "easy",
      chosen: true,
      sameCovers: false,
    }),
  );
  vi.mocked(commands.launchProfile).mockResolvedValue(ok(null));
  vi.mocked(commands.setVariant).mockResolvedValue(ok(null));
  setControlsShown("galaxy");
}

test("a mod with variants plays the one chosen, or another from the arrow", async () => {
  withVariants();
  renderDetail();
  expect(await screen.findByText("2 variants")).toBeInTheDocument();
  // The variant played leads what it runs on; its description is in the tab.
  expect(screen.getByRole("button", { name: "Easy" }).parentElement).toHaveTextContent(
    /^Variant: Easy · Runs on/,
  );
  expect(screen.getAllByText("Fewer enemies.")).toHaveLength(1);
  await userEvent.click(await screen.findByRole("button", { name: "Play" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenCalledWith("keen4-1", null, null, false, null, "en"),
  );
  await userEvent.click(screen.getByRole("button", { name: "Other variants" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "Hard" }));
  await vi.waitFor(() =>
    expect(commands.launchProfile).toHaveBeenLastCalledWith(
      "keen4-1",
      null,
      "hard",
      false,
      null,
      "en",
    ),
  );
});

test("the variant's name under the title leads to it in the Variants tab", async () => {
  withVariants();
  const scrolled: Element[] = [];
  Element.prototype.scrollIntoView = vi.fn(function (this: Element) {
    scrolled.push(this);
  });
  renderDetail();
  await userEvent.click(await screen.findByRole("button", { name: "Easy" }));
  expect(await screen.findByRole("tab", { name: "Variants 2" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await vi.waitFor(() => expect(scrolled).toHaveLength(1));
  expect(scrolled[0]).toHaveTextContent("Current");
  expect(scrolled[0]).toHaveTextContent("Easy");
});

test("the library card's link opens the Variants tab at the variant played", async () => {
  withVariants();
  const scrolled: Element[] = [];
  Element.prototype.scrollIntoView = vi.fn(function (this: Element) {
    scrolled.push(this);
  });
  render(
    <QueryClientProvider
      client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}
    >
      <ProfileDetail profileId="keen4-1" show="variant" />
    </QueryClientProvider>,
  );
  expect(await screen.findByRole("tab", { name: "Variants 2" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await vi.waitFor(() => expect(scrolled).toHaveLength(1));
  expect(scrolled[0]).toHaveTextContent("Easy");
});

test("the library card's saves link opens the Saves tab, also beside variants", async () => {
  withVariants();
  render(
    <QueryClientProvider
      client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}
    >
      <ProfileDetail profileId="keen4-1" show="saves" />
    </QueryClientProvider>,
  );
  expect(await screen.findByRole("tab", { name: /^Saves/ })).toHaveAttribute(
    "aria-selected",
    "true",
  );
});

test("the Readme tab follows the variant played", async () => {
  withVariants();
  const readme = (text: string) =>
    ok([{ file: "CLOUDS.TXT", text, html: false, pdf: false, word: false }]);
  vi.mocked(commands.modReadmes).mockResolvedValue(readme("Easy and hard, in black and white."));
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: "Readme" }));
  expect(await screen.findByText("Easy and hard, in black and white.")).toBeInTheDocument();

  // Hard is made current: the variant has its own documents.
  const listed = await commands.listProfiles();
  const variants = await commands.listVariants("keen4-1");
  if (listed.status !== "ok" || variants.status !== "ok") throw new Error("mocked above");
  const hard = variants.data!.variants[0].variant;
  vi.mocked(commands.listProfiles).mockResolvedValue(
    ok([{ ...listed.data[0], activeVariant: hard }]),
  );
  vi.mocked(commands.modReadmes).mockResolvedValue(readme("Now in green."));
  await userEvent.click(screen.getByRole("tab", { name: "Variants 2" }));
  await userEvent.click(
    await screen.findByRole("button", { name: "Make Hard current without playing" }),
  );
  await userEvent.click(screen.getByRole("tab", { name: "Readme" }));
  expect(await screen.findByText("Now in green.")).toBeInTheDocument();
});

test("a mod with variants opens on them, the first tab", async () => {
  withVariants();
  vi.mocked(commands.modReadmes).mockResolvedValue(
    ok([{ file: "README.TXT", text: "Hello.", html: false, pdf: false, word: false }]),
  );
  renderDetail();
  const tab = await screen.findByRole("tab", { name: "Variants 2" });
  expect(tab).toHaveAttribute("aria-selected", "true");
  expect(screen.getAllByRole("tab")[0]).toBe(tab);
  expect(screen.getAllByRole("tab")[1]).toHaveTextContent("Readme");
});

test("the Variants tab lists them and makes one current without playing", async () => {
  withVariants();
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: "Variants 2" }));
  const rows = await screen.findAllByRole("listitem");
  expect(rows[0]).toHaveTextContent("Hard");
  expect(rows[0]).toHaveTextContent("Default");
  expect(rows[0]).toHaveTextContent("Not played yet");
  expect(rows[1]).toHaveTextContent("Current");
  expect(rows[1]).not.toHaveTextContent("Default");
  expect(rows[1]).toHaveTextContent("2 saves");
  expect(screen.getByRole("button", { name: "Easy is already current" })).toBeDisabled();
  await userEvent.click(screen.getByRole("button", { name: "Make Hard current without playing" }));
  expect(commands.setVariant).toHaveBeenCalledWith("keen4-1", "hard");
  expect(await screen.findByText(/“Hard” is current now/)).toBeInTheDocument();
  expect(commands.launchProfile).not.toHaveBeenCalled();
  // Its name does it too; the current one's doesn't.
  expect(within(rows[1]).queryByRole("button", { name: "Easy" })).not.toBeInTheDocument();
  vi.mocked(commands.setVariant).mockClear();
  await userEvent.click(within(rows[0]).getByRole("button", { name: "Hard" }));
  expect(commands.setVariant).toHaveBeenCalledWith("keen4-1", "hard");

  // The Saves tab says whose saves they are.
  await userEvent.click(screen.getByRole("tab", { name: /^Saves/ }));
  expect(await screen.findByText(/Saves of the variant/)).toHaveTextContent("Easy");
});

test("saves imported from a folder go into the variant or world played, as the dialog says", async () => {
  vi.mocked(openDialog).mockResolvedValue(String.raw`C:\Games\OLD`);
  vi.mocked(commands.folderSaves).mockResolvedValue(
    ok({ saves: [save("SAVEGAM0.CK4", 1, "old")], settings: 0, loose: false }),
  );
  withVariants();
  const { unmount } = renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /^Saves/ }));
  await userEvent.click(await screen.findByRole("button", { name: "Import from folder…" }));
  const dialog = await screen.findByRole("dialog", { name: "Import saves from “OLD”" });
  expect(
    within(dialog).getByText(
      "The saves go into the variant you’re playing, “Easy”. They have to be from that variant.",
    ),
  ).toBeInTheDocument();
  unmount();

  withWorlds();
  renderDetail();
  await userEvent.click(await screen.findByRole("tab", { name: /^Saves/ }));
  await userEvent.click(await screen.findByRole("button", { name: "Import from folder…" }));
  const worldDialog = await screen.findByRole("dialog", { name: "Import saves from “OLD”" });
  expect(
    within(worldDialog).getByText(/^The saves go into the world you’re playing, “.+”\./),
  ).toBeInTheDocument();
});
