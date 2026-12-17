import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import App from "./App";

vi.mock("@/lib/ipc", () => ({
  ipc: {
    getAppInfo: vi.fn().mockResolvedValue({
      name: "OpenDEV",
      version: "0.1.0",
      os: "linux",
      data_dir: "/home/user/.local/share/opendev",
      config_dir: "/home/user/.config/opendev",
      db_path: "/home/user/.local/share/opendev/opendev.sqlite",
    }),
    getSystemHealth: vi.fn().mockResolvedValue({
      cpu_usage_percent: 12.5,
      memory_used_mb: 4096,
      memory_total_mb: 16384,
      disk_used_gb: 120,
      disk_total_gb: 500,
      uptime_secs: 7200,
      health_score: 94,
      running_services: 1,
      stopped_services: 2,
      not_installed_services: 3,
      os_name: "Fedora Linux 45",
      arch: "x86_64",
    }),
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
    ]),
    listSites: vi.fn().mockResolvedValue([]),
    listInstalledRuntimes: vi.fn().mockResolvedValue([]),
    listDatabaseConnections: vi.fn().mockResolvedValue([
      {
        engine: "mariadb",
        host: "127.0.0.1",
        port: 3306,
        username: "root",
        uri: "mysql://root@127.0.0.1:3306",
      },
    ]),
    getRecentLogs: vi.fn().mockResolvedValue([]),
    getAvailableRuntimes: vi.fn().mockResolvedValue([
      {
        kind: "php",
        version: "8.4.23",
        os: "linux",
        arch: "x86_64",
        url: "https://example.test/php-8.4.23-linux-x86_64.tar.gz",
        sha256: "a".repeat(64),
        size_bytes: 31_024_351,
      },
    ]),
    installRuntime: vi.fn().mockResolvedValue({
      id: "php-8.4.23-linux-x86_64",
      kind: "php",
      version: "8.4.23",
      install_path: "/tmp/php-8.4.23",
      sha256: "a".repeat(64),
      is_default: true,
      installed_at: "2026-12-07T00:00:00Z",
    }),
    uninstallRuntime: vi.fn().mockResolvedValue(undefined),
    setDefaultRuntime: vi.fn().mockResolvedValue(undefined),
    onRuntimeInstallProgress: vi.fn().mockResolvedValue(vi.fn()),
    getSettings: vi.fn().mockResolvedValue({
      theme: "dark",
      default_tld: "test",
      restore_conflicts_on_exit: true,
      launch_at_login: false,
      auto_start_services: true,
    }),
    setTheme: vi.fn().mockResolvedValue({
      theme: "light",
      default_tld: "test",
      restore_conflicts_on_exit: true,
      launch_at_login: false,
      auto_start_services: true,
    }),
  },
}));

describe("OpenDEV App Shell", () => {
  it("renders sidebar navigation, health badge, and navigates between views", async () => {
    render(<App />);
    expect(await screen.findByText("OpenDEV")).toBeInTheDocument();
    expect(await screen.findByText("Health 94%")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("link", { name: "Services" }));
    expect(await screen.findByText("Caddy Web Server")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("link", { name: "Databases" }));
    expect(await screen.findByText("mysql://root@127.0.0.1:3306")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("link", { name: "Sites" }));
    expect(await screen.findByText("No sites configured yet")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("link", { name: "Dev Tools" }));
    expect(await screen.findByText("Installed dev tools (0)")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Toggle color theme" }));
    expect(document.documentElement.classList.contains("dark")).toBe(false);
  });

  it("installs an available runtime from the App Store", async () => {
    const { ipc } = await import("@/lib/ipc");
    render(<App />);

    fireEvent.click(await screen.findByRole("link", { name: "App Store" }));
    expect(await screen.findByText("8.4.23")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Install/i }));
    await waitFor(() =>
      expect(ipc.installRuntime).toHaveBeenCalledWith("php", "8.4.23")
    );
  });
});
