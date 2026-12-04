import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { events } from "../bindings";
import { useContentsEvents } from "./queries";

vi.mock("../bindings", () => ({
  commands: {},
  events: { contentsUpdated: { listen: vi.fn() } },
}));

function Events() {
  useContentsEvents();
  return null;
}

test("mods classified in the background show their label", () => {
  const client = new QueryClient();
  const invalidate = vi.spyOn(client, "invalidateQueries");
  let emit: () => void = () => {};
  vi.mocked(events.contentsUpdated.listen).mockImplementation((handler) => {
    emit = () => handler({ payload: 3 } as never);
    return Promise.resolve(() => {});
  });
  render(
    <QueryClientProvider client={client}>
      <Events />
    </QueryClientProvider>,
  );
  emit();
  expect(invalidate).toHaveBeenCalledWith({ queryKey: ["profiles"] });
});
