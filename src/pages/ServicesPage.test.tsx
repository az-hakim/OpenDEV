import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it, vi } from "vitest";
import { ServicesPage } from "./ServicesPage";

const { listServices, startService } = vi.hoisted(() => ({
  listServices: vi.fn().mockResolvedValue([
    {
      id: "caddy",
      name: "Caddy Web Server",
      kind: "caddy",
      status: "stopped",
      port: 8080,
      version: null,
      auto_start: true,
      restart_policy: "on_failure",
      pid: null,
      log_path: null,
    },
    {
      id: "mariadb",
      name: "MariaDB",
      kind: "mariadb",
      status: "not_installed",
      port: 3306,
      version: null,
      auto_start: false,
      restart_policy: "on_failure",
      pid: null,
      log_path: null,
    },
  ]),
  startService: vi.fn().mockResolvedValue(4242),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    listServices,
    startService,
    stopSupervisedService: vi.fn(),
    setServiceAutoStart: vi.fn(),
  },
}));

describe("ServicesPage", () => {
  it("starts an installed service and disables uninstalled ones", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <MemoryRouter>
          <ServicesPage />
        </MemoryRouter>
      </QueryClientProvider>
    );

    const startButtons = await screen.findAllByRole("button", { name: "Start" });
    expect(startButtons).toHaveLength(2);
    const installed = startButtons[0];
    const uninstalled = startButtons[1];
    if (!installed || !uninstalled) throw new Error("missing start buttons");
    expect(uninstalled).toBeDisabled();

    fireEvent.click(installed);
    await waitFor(() => expect(startService).toHaveBeenCalledWith("caddy"));
  });
});
