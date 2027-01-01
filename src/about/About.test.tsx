import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { expect, test, vi } from "vitest";
import { commands } from "../bindings";
import { About } from "./About";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(() => Promise.resolve()) }));
vi.mock("../bindings", () => ({
  commands: { appInfo: vi.fn(), runtimeStatus: vi.fn(), diagnostics: vi.fn() },
}));

function renderAbout() {
  vi.mocked(commands.appInfo).mockResolvedValue({
    status: "ok",
    data: {
      version: "0.1.0",
      dataDir: "/d",
      defaultDataDir: "/d",
      schemaVersion: 4,
      updatesByPackageManager: false,
    },
  });
  vi.mocked(commands.runtimeStatus).mockResolvedValue({
    status: "ok",
    data: {
      active: null,
      pinnedVersion: "0.83.0",
      downloadAvailable: true,
    },
  });
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <About />
    </QueryClientProvider>,
  );
}

test("credits the author with a link to the PCKF profile", async () => {
  renderAbout();
  expect(screen.getByText(/Made by/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "transporthummel" }));
  expect(openUrl).toHaveBeenCalledWith("https://pckf.com/memberlist.php?mode=viewprofile&u=16709");
});

test("links the website", async () => {
  renderAbout();
  await userEvent.click(screen.getByRole("button", { name: "Website" }));
  expect(openUrl).toHaveBeenCalledWith("https://transporthummel.github.io/BloogBase/");
});

test("diagnostics are shown, copied and taken to a new issue", async () => {
  vi.mocked(commands.diagnostics).mockResolvedValue({
    status: "ok",
    data: "### BloogBase diagnostics",
  });
  const user = userEvent.setup();
  const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  renderAbout();
  await user.click(screen.getByRole("button", { name: "Diagnostics" }));
  expect(await screen.findByText("### BloogBase diagnostics")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Copy and open an issue" }));
  expect(writeText).toHaveBeenCalledWith("### BloogBase diagnostics");
  expect(openUrl).toHaveBeenCalledWith("https://github.com/transporthummel/BloogBase/issues/new");
  expect(screen.getByRole("button", { name: "Copied" })).toBeInTheDocument();
});

test("players without a GitHub account can write an email", async () => {
  renderAbout();
  await userEvent.click(screen.getByRole("button", { name: "bloogbase@transporthummel.de" }));
  expect(openUrl).toHaveBeenCalledWith(
    "mailto:bloogbase@transporthummel.de?subject=BloogBase%20feedback",
  );
});

test("diagnostics can be taken to an email", async () => {
  vi.mocked(commands.diagnostics).mockResolvedValue({
    status: "ok",
    data: "### BloogBase diagnostics",
  });
  const user = userEvent.setup();
  const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  renderAbout();
  await user.click(screen.getByRole("button", { name: "Diagnostics" }));
  await screen.findByText("### BloogBase diagnostics");
  await user.click(screen.getByRole("button", { name: "Copy and write an email" }));
  expect(writeText).toHaveBeenCalledWith("### BloogBase diagnostics");
  expect(openUrl).toHaveBeenCalledWith(
    "mailto:bloogbase@transporthummel.de?subject=BloogBase%20problem%20report",
  );
});

test("without an email program it says what to do instead", async () => {
  vi.mocked(openUrl).mockRejectedValue(new Error("no app"));
  renderAbout();
  await userEvent.click(screen.getByRole("button", { name: "bloogbase@transporthummel.de" }));
  expect(await screen.findByText(/^No email program found\. Copy the address/)).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Diagnostics" }));
  const write = await screen.findByRole("button", { name: "Copy and write an email" });
  await waitFor(() => expect(write).toBeEnabled());
  await userEvent.click(write);
  expect(await screen.findByText(/The report is copied: paste it into an email to/)).toBeVisible();
  vi.mocked(openUrl).mockResolvedValue();
});
