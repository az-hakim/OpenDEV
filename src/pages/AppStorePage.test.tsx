import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AppStorePage } from "./AppStorePage";

const { installRuntime, uninstallRuntime } = vi.hoisted(() => ({
  installRuntime: vi.fn().mockResolvedValue({
    id: "pnpm-12.29.0-linux-x86_64",
    kind: "pnpm",
    version: "12.29.0",
    install_path: "/data/runtimes/pnpm/12.29.0",
    sha256: "a".repeat(64),
    is_default: true,
    installed_at: "2026-12-17T00:00:00Z",
  }),
  uninstallRuntime: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    getAvailableRuntimes: vi.fn().mockResolvedValue([
      {
        kind: "caddy",
        version: "2.11.9",
        os: "linux",
        arch: "x86_64",
        url: "https://example.test/caddy.tar.gz",
        sha256: "a".repeat(64),
        size_bytes: 18_000_000,
      },
      {
        kind: "pnpm",
        version: "12.29.0",
        os: "linux",
        arch: "x86_64",
        url: "https://example.test/pnpm.tar.gz",
        sha256: "b".repeat(64),
        size_bytes: 28_000_000,
      },
      {
        kind: "deno",
        version: "2.9.10",
        os: "linux",
        arch: "x86_64",
        url: "https://example.test/deno.zip",
        sha256: "c".repeat(64),
        size_bytes: 43_000_000,
      },
    ]),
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
    installRuntime,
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

  it("shows and installs developer tools on the Dev Tools view", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <AppStorePage devToolsOnly />
      </QueryClientProvider>
    );

    expect(await screen.findByText("pnpm")).toBeInTheDocument();
    expect(
      screen.getByText("Secure TypeScript/JavaScript runtime with a built-in package manager.")
    ).toBeInTheDocument();
    expect(screen.queryByText("Caddy")).not.toBeInTheDocument();
    const [firstInstall] = screen.getAllByRole("button", { name: /Install/i });
    if (!firstInstall) throw new Error("expected an install button");
    fireEvent.click(firstInstall);
    await waitFor(() =>
      expect(installRuntime).toHaveBeenCalledWith("pnpm", "12.29.0")
    );
  });
});
