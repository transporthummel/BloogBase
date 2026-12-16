import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { commands } from "../bindings";
import { ResetSection } from "./Settings";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tanstack/react-router", () => ({ Link: vi.fn(), useNavigate: vi.fn() }));
vi.mock("../bindings", () => ({
  commands: { resetSettings: vi.fn(), setTitleBarTheme: vi.fn() },
}));

beforeEach(() => {
  vi.clearAllMocks();
  vi.mocked(commands.resetSettings).mockResolvedValue({ status: "ok", data: null });
  vi.mocked(commands.setTitleBarTheme).mockResolvedValue(undefined as never);
});

function renderSection(onReset = vi.fn()) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <ResetSection onReset={onReset} />
    </QueryClientProvider>,
  );
  return onReset;
}

test("resets the settings and the dialogs not to show again, not the language, DOSBox or patches", async () => {
  localStorage.setItem("bloogbase.theme", "light");
  localStorage.setItem("bloogbase.language", "de");
  localStorage.setItem("bloogbase.controlsShown", '["galaxy"]');
  localStorage.setItem("bloogbase.newLevelsShown", '["pack"]');
  localStorage.setItem("bloogbase.lastVersion", "1.0.0");
  const onReset = renderSection();

  await userEvent.click(screen.getByRole("button", { name: "Reset settings…" }));
  const dosbox = screen.getByRole("checkbox", { name: /DOSBox settings/ });
  const patches = screen.getByRole("checkbox", { name: /custom patches/ });
  expect(dosbox).not.toBeChecked();
  expect(patches).not.toBeChecked();
  await userEvent.click(screen.getByRole("button", { name: "Reset" }));

  expect(commands.resetSettings).toHaveBeenCalledWith(false, false);
  expect(await screen.findByRole("status")).toHaveTextContent("Reset.");
  expect(onReset).toHaveBeenCalledOnce();
  expect(localStorage.getItem("bloogbase.theme")).toBeNull();
  expect(localStorage.getItem("bloogbase.controlsShown")).toBeNull();
  expect(localStorage.getItem("bloogbase.newLevelsShown")).toBeNull();
  expect(localStorage.getItem("bloogbase.language")).toBe("de");
  expect(localStorage.getItem("bloogbase.lastVersion")).toBe("1.0.0");
});

test("resets the DOSBox settings and custom patches when ticked", async () => {
  renderSection();
  await userEvent.click(screen.getByRole("button", { name: "Reset settings…" }));
  await userEvent.click(screen.getByRole("checkbox", { name: /DOSBox settings/ }));
  await userEvent.click(screen.getByRole("checkbox", { name: /custom patches/ }));
  await userEvent.click(screen.getByRole("button", { name: "Reset" }));
  expect(commands.resetSettings).toHaveBeenCalledWith(true, true);
});

test("cancel changes nothing", async () => {
  localStorage.setItem("bloogbase.theme", "light");
  renderSection();
  await userEvent.click(screen.getByRole("button", { name: "Reset settings…" }));
  await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(commands.resetSettings).not.toHaveBeenCalled();
  expect(localStorage.getItem("bloogbase.theme")).toBe("light");
});
