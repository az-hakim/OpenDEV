import { useEffect, useState } from "react";
import { Download, Package, ShieldCheck, Trash2 } from "lucide-react";
import type { ManifestArtifact } from "@/bindings";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  useAvailableRuntimes,
  useInstalledRuntimes,
  useRuntimeActions,
} from "@/hooks/useDashboardData";
import { ipc } from "@/lib/ipc";

const KIND_LABELS: Record<string, string> = {
  php: "PHP",
  node: "Node.js",
  caddy: "Caddy",
  mariadb: "MariaDB",
  postgres: "PostgreSQL",
  redis: "Redis",
  mailpit: "Mailpit",
  cloudflared: "cloudflared",
  composer: "Composer",
  pnpm: "pnpm",
  bun: "Bun",
  yarn: "Yarn",
  deno: "Deno",
};

const DEV_TOOL_KINDS = new Set(["composer", "pnpm", "bun", "yarn", "deno"]);

const TOOL_HINTS: Record<string, string> = {
  composer: "PHP dependency manager — run it with your installed PHP runtime.",
  pnpm: "Fast, disk-efficient JavaScript package manager.",
  bun: "All-in-one JavaScript runtime, package manager, and test runner — includes bunx.",
  yarn: "JavaScript package manager — run it with your installed Node.js runtime.",
  deno: "Secure TypeScript/JavaScript runtime with a built-in package manager.",
};

function megabytes(bytes: number): string {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function AppStorePage({ devToolsOnly = false }: { devToolsOnly?: boolean }) {
  const available = useAvailableRuntimes();
  const installed = useInstalledRuntimes();
  const { installRuntime, uninstallRuntime, setDefaultRuntime } = useRuntimeActions();

  const belongsHere = (kind: string) => DEV_TOOL_KINDS.has(kind) === devToolsOnly;
  const availableItems = (available.data ?? []).filter((artifact) => belongsHere(artifact.kind));
  const installedItems = (installed.data ?? []).filter((runtime) => belongsHere(runtime.kind));

  const [active, setActive] = useState<ManifestArtifact | null>(null);
  const [progress, setProgress] = useState<{ downloaded: number; total: number } | null>(null);
  const [installError, setInstallError] = useState<string | null>(null);
  const [confirmUninstall, setConfirmUninstall] = useState<string | null>(null);
  const actionError = uninstallRuntime.error ?? setDefaultRuntime.error;

  useEffect(() => {
    const unlisten = ipc.onRuntimeInstallProgress((payload) => {
      setProgress({ downloaded: payload.downloaded_bytes, total: payload.total_bytes });
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  const handleInstall = (artifact: ManifestArtifact) => {
    setInstallError(null);
    setProgress(null);
    setActive(artifact);
    installRuntime.mutate(
      { kind: artifact.kind, version: artifact.version },
      {
        onError: (error) =>
          setInstallError(error instanceof Error ? error.message : "Install failed"),
        onSettled: () => {
          setActive(null);
          setProgress(null);
        },
      }
    );
  };

  const isInstalled = (artifact: ManifestArtifact) =>
    installedItems.some((rt) => rt.kind === artifact.kind && rt.version === artifact.version);

  const percent =
    progress && progress.total > 0
      ? Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
      : 0;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">
            {devToolsOnly ? "Dev Tools" : "App Store"}
          </h1>
          <p className="text-sm text-muted-foreground">
            {devToolsOnly
              ? "Verified developer tools and package managers installed strictly into OpenDEV's app data directory."
              : "SHA-256 verified runtimes and servers installed strictly into OpenDEV's app data directory."}
          </p>
        </div>
        <Badge variant="success">
          <ShieldCheck className="h-3.5 w-3.5" />
          SHA-256 Verified Manifest
        </Badge>
      </div>

      {installError ? (
        <Card>
          <CardContent className="p-4 text-sm text-destructive">{installError}</CardContent>
        </Card>
      ) : null}

      {actionError ? (
        <Card>
          <CardContent className="p-4 text-sm text-destructive">
            {actionError instanceof Error ? actionError.message : "Runtime action failed"}
          </CardContent>
        </Card>
      ) : null}

      <Card>
        <CardHeader>
          <CardTitle>
            {devToolsOnly ? "Available dev tools" : "Available for this platform"}
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          {available.isLoading ? (
            <p className="text-sm text-muted-foreground">Reading runtime manifest...</p>
          ) : available.isError ? (
            <p className="text-sm text-destructive">
              Failed to load manifest:{" "}
              {available.error instanceof Error ? available.error.message : "Unknown error"}
            </p>
          ) : availableItems.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              {devToolsOnly
                ? "No dev tools are available for this OS and architecture yet."
                : "The manifest has no artifacts for this OS and architecture yet."}
            </p>
          ) : (
            availableItems.map((artifact) => {
              const installing =
                active?.kind === artifact.kind && active.version === artifact.version;
              return (
                <div
                  key={`${artifact.kind}-${artifact.version}`}
                  className="rounded-md border px-3 py-2"
                >
                  <div className="flex flex-wrap items-center justify-between gap-3 text-sm">
                    <div className="flex items-center gap-2">
                      <Package className="h-4 w-4 text-muted-foreground" />
                      <span className="font-medium">
                        {KIND_LABELS[artifact.kind] ?? artifact.kind}
                      </span>
                      <Badge variant="muted" className="font-mono">
                        {artifact.version}
                      </Badge>
                      <span className="font-mono text-xs text-muted-foreground">
                        {artifact.arch} · {megabytes(artifact.size_bytes)}
                      </span>
                    </div>
                    {isInstalled(artifact) ? (
                      <Badge variant="success">Installed</Badge>
                    ) : (
                      <Button
                        size="sm"
                        disabled={installRuntime.isPending}
                        onClick={() => handleInstall(artifact)}
                      >
                        <Download className="h-3.5 w-3.5" />
                        Install
                      </Button>
                    )}
                  </div>
                  {TOOL_HINTS[artifact.kind] ? (
                    <p className="mt-1 text-xs text-muted-foreground">
                      {TOOL_HINTS[artifact.kind]}
                    </p>
                  ) : null}
                  {installing ? (
                    <div className="mt-2 space-y-1">
                      <div className="h-1.5 overflow-hidden rounded-full bg-secondary">
                        <div
                          className="h-full bg-primary transition-all"
                          style={{ width: `${percent}%` }}
                        />
                      </div>
                      <p className="font-mono text-[11px] text-muted-foreground">
                        {progress
                          ? `${megabytes(progress.downloaded)} / ${megabytes(progress.total)} (${percent}%)`
                          : "starting download..."}
                      </p>
                    </div>
                  ) : null}
                </div>
              );
            })
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>
            {devToolsOnly ? "Installed dev tools" : "Installed Runtimes"} ({installedItems.length})
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          {installed.isLoading ? (
            <p className="text-sm text-muted-foreground">
              {devToolsOnly ? "Checking installed dev tools..." : "Checking installed runtimes..."}
            </p>
          ) : installed.isError ? (
            <p className="text-sm text-destructive">
              Failed to load {devToolsOnly ? "dev tools" : "runtimes"}:{" "}
              {installed.error instanceof Error ? installed.error.message : "Unknown error"}
            </p>
          ) : installedItems.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              {devToolsOnly
                ? "Nothing installed yet. Pick a dev tool above to download and verify it."
                : "Nothing installed yet. Pick a runtime above to download and verify it."}
            </p>
          ) : (
            installedItems.map((runtime) => (
              <div
                key={runtime.id}
                className="flex flex-wrap items-center justify-between gap-3 rounded-md border px-3 py-2 text-sm"
              >
                <div className="flex items-center gap-2">
                  <span className="font-medium uppercase">
                    {KIND_LABELS[runtime.kind] ?? runtime.kind} {runtime.version}
                  </span>
                  {runtime.is_default ? <Badge variant="default">Default</Badge> : null}
                  <span className="font-mono text-xs text-muted-foreground">
                    {runtime.install_path}
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  {runtime.is_default ? null : (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={setDefaultRuntime.isPending}
                      onClick={() => setDefaultRuntime.mutate(runtime.id)}
                    >
                      Set default
                    </Button>
                  )}
                  <Button
                    variant={confirmUninstall === runtime.id ? "destructive" : "ghost"}
                    size={confirmUninstall === runtime.id ? "sm" : "icon"}
                    aria-label={
                      confirmUninstall === runtime.id
                        ? `Confirm uninstall ${runtime.id}`
                        : `Uninstall ${runtime.id}`
                    }
                    disabled={uninstallRuntime.isPending}
                    onClick={() => {
                      if (confirmUninstall === runtime.id) {
                        setConfirmUninstall(null);
                        uninstallRuntime.mutate(runtime.id);
                      } else {
                        setConfirmUninstall(runtime.id);
                      }
                    }}
                  >
                    <Trash2 className="h-4 w-4" />
                    {confirmUninstall === runtime.id ? "Confirm" : null}
                  </Button>
                </div>
              </div>
            ))
          )}
        </CardContent>
      </Card>
    </div>
  );
}
