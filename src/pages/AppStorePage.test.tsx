import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AppStorePage } from "./AppStorePage";

const { uninstallRuntime } = vi.hoisted(() => ({
  uninstallRuntime: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    getAvailableRuntimes: vi.fn().mockResolvedValue([]),
    listInstalledRuntimes: vi.fn().mockResolvedValue([
      {
        id: "caddy-2.11.9-linux-x86_64",
        kind: "caddy",
        version: "2.11.9",
        install_path: "/data/runtimes/caddy/2.11.9",
        sha256: "a".repeat(64),
        is_default: true,
        installed_at: "2026-12-17T00:00:00Z",
      },
    ]),
    installRuntime: vi.fn(),
    uninstallRuntime,
    setDefaultRuntime: vi.fn(),
    onRuntimeInstallProgress: vi.fn().mockResolvedValue(vi.fn()),
  },
}));

describe("AppStorePage", () => {
  it("requires confirmation before uninstalling a runtime", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <AppStorePage />
      </QueryClientProvider>
    );

    fireEvent.click(await screen.findByRole("button", { name: /Uninstall caddy/ }));
    expect(uninstallRuntime).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: /Confirm uninstall caddy/ }));
    await waitFor(() =>
      expect(uninstallRuntime).toHaveBeenCalledWith("caddy-2.11.9-linux-x86_64")
    );
  });
});
