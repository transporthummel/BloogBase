import { QueryClient } from "@tanstack/react-query";

/**
 * The app's query client. Its queries and mutations call the app's own
 * backend, not the network, so they run offline too; by default TanStack
 * Query holds them back while the system says it's offline. What does go
 * online (downloads, the mod list) fails or waits in the backend itself.
 */
export function createQueryClient() {
  return new QueryClient({
    defaultOptions: {
      queries: { networkMode: "always" },
      mutations: { networkMode: "always" },
    },
  });
}
