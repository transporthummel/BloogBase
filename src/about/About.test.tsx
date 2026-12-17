import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { expect, test, vi } from "vitest";
import { commands } from "../bindings";
import { About } from "./About";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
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
  for (const name of ["Email", "bloogbase@transporthummel.de"]) {
    vi.mocked(openUrl).mockClear();
    await userEvent.click(screen.getByRole("button", { name }));
    expect(openUrl).toHaveBeenCalledWith(
      "mailto:bloogbase@transporthummel.de?subject=BloogBase%20feedback",
    );
  }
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
