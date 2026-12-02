import { onlineManager } from "@tanstack/react-query";
import { afterEach, expect, test } from "vitest";
import { createQueryClient } from "./queryClient";

afterEach(() => onlineManager.setOnline(true));

test("runs queries and mutations offline, as they call the app's own backend", async () => {
  onlineManager.setOnline(false);
  const client = createQueryClient();
  await expect(client.fetchQuery({ queryKey: ["x"], queryFn: () => "local" })).resolves.toBe(
    "local",
  );
  const mutation = client.getMutationCache().build(client, { mutationFn: async () => "removed" });
  await expect(mutation.execute(undefined)).resolves.toBe("removed");
});
