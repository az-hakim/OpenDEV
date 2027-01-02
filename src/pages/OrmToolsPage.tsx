import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { Download, Layers, Package, Play, RefreshCw, Trash2 } from "lucide-react";
import type { OrmCommandOutput, OrmKind } from "@/bindings";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  useGlobalOrmActions,
  useGlobalOrms,
  useRunOrmAction,
  useSiteOrms,
} from "@/hooks/useDashboardData";

const ORM_LABELS: Record<string, string> = {
  prisma: "Prisma",
  drizzle: "Drizzle",
  typeorm: "TypeORM",
  sequelize: "Sequelize",
  mikroorm: "MikroORM",
  knex: "Knex",
};

function OutputPanel({ output }: { output: OrmCommandOutput }) {
  return (
    <div className="space-y-2 rounded-md border bg-secondary/40 p-3">
      <div className="flex items-center gap-2 text-xs">
        <Badge variant={output.success ? "success" : "danger"}>
          {output.success ? "Success" : "Failed"}
        </Badge>
        <span className="font-mono text-muted-foreground">
          {output.action}
          {output.exit_code !== null ? ` · exit ${output.exit_code}` : ""}
        </span>
      </div>
      {output.stdout ? (
        <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-words font-mono text-xs">
          {output.stdout}
        </pre>
      ) : null}
      {output.stderr ? (
        <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-words font-mono text-xs text-destructive">
          {output.stderr}
        </pre>
      ) : null}
      {!output.stdout && !output.stderr ? (
        <p className="text-xs text-muted-foreground">(no output)</p>
      ) : null}
    </div>
  );
}

export function OrmToolsPage() {
  const queryClient = useQueryClient();
  const { data: siteOrms, isLoading, isError, error } = useSiteOrms();
  const runAction = useRunOrmAction();
  const globalOrms = useGlobalOrms();
  const { install: installGlobal, uninstall: uninstallGlobal } = useGlobalOrmActions();
  const [confirming, setConfirming] = useState<string | null>(null);
  const [result, setResult] = useState<{ key: string; output: OrmCommandOutput } | null>(null);
  const [confirmingGlobal, setConfirmingGlobal] = useState<OrmKind | null>(null);
  const [globalResult, setGlobalResult] = useState<{
    key: OrmKind;
    output: OrmCommandOutput;
  } | null>(null);

  const globalAction = installGlobal.isPending ? installGlobal : uninstallGlobal;
  const globalActionError = installGlobal.error ?? uninstallGlobal.error;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">ORM Tools</h1>
          <p className="text-sm text-muted-foreground">
            Detect project-local ORMs, run allow-listed schema diff, migration, and seed actions, and
            manage ORM CLIs in OpenDEV&apos;s global npm prefix.
          </p>
        </div>
        <Button
          variant="outline"
          size="sm"
          onClick={() => {
            void queryClient.invalidateQueries({ queryKey: ["siteOrms"] });
            void queryClient.invalidateQueries({ queryKey: ["globalOrms"] });
          }}
        >
          <RefreshCw className="h-3.5 w-3.5" />
          Rescan
        </Button>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Global ORM CLIs</CardTitle>
          <p className="text-xs text-muted-foreground">
            Installed with npm into OpenDEV&apos;s app-data prefix (`orms/global`) using
            `--ignore-scripts`; the system-wide npm prefix is never touched.
          </p>
        </CardHeader>
        <CardContent className="space-y-3">
          {globalActionError ? (
            <p className="text-sm text-destructive">
              {globalActionError instanceof Error
                ? globalActionError.message
                : "Global ORM action failed"}
            </p>
          ) : null}
          {globalOrms.isLoading ? (
            <p className="text-sm text-muted-foreground">Reading global ORM tools...</p>
          ) : globalOrms.isError ? (
            <p className="text-sm text-destructive">
              Failed to load global ORM tools:{" "}
              {globalOrms.error instanceof Error ? globalOrms.error.message : "Unknown error"}
            </p>
          ) : (
            (globalOrms.data ?? []).map((cli) => {
              const label = ORM_LABELS[cli.kind] ?? cli.kind;
              const confirmingThis = confirmingGlobal === cli.kind;
              return (
                <div
                  key={cli.kind}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-md border px-3 py-2 text-sm"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <Package className="h-4 w-4 text-muted-foreground" />
                    <span className="font-medium">{label}</span>
                    <Badge variant="muted" className="font-mono">
                      {cli.package}
                    </Badge>
                    {cli.installed ? (
                      <Badge variant="success">
                        Installed{cli.version ? ` v${cli.version}` : ""}
                      </Badge>
                    ) : (
                      <Badge variant="muted">Not installed</Badge>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={globalAction.isPending}
                      aria-label={`${cli.installed ? "Update" : "Install"} global ${label}`}
                      onClick={() => {
                        setConfirmingGlobal(null);
                        setGlobalResult(null);
                        installGlobal.mutate(cli.kind, {
                          onSuccess: (output) =>
                            setGlobalResult({ key: cli.kind, output }),
                        });
                      }}
                    >
                      <Download className="h-3.5 w-3.5" />
                      {cli.installed ? "Install latest" : "Install"}
                    </Button>
                    {cli.installed ? (
                      <Button
                        size="sm"
                        variant={confirmingThis ? "destructive" : "ghost"}
                        disabled={globalAction.isPending}
                        aria-label={
                          confirmingThis
                            ? `Confirm uninstall global ${label}`
                            : `Uninstall global ${label}`
                        }
                        onClick={() => {
                          if (!confirmingThis) {
                            setConfirmingGlobal(cli.kind);
                            return;
                          }
                          setConfirmingGlobal(null);
                          setGlobalResult(null);
                          uninstallGlobal.mutate(cli.kind, {
                            onSuccess: (output) =>
                              setGlobalResult({ key: cli.kind, output }),
                          });
                        }}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        {confirmingThis ? "Confirm" : "Uninstall"}
                      </Button>
                    ) : null}
                  </div>
                </div>
              );
            })
          )}
          {globalResult ? <OutputPanel output={globalResult.output} /> : null}
        </CardContent>
      </Card>

      {runAction.error ? (
        <Card>
          <CardContent className="p-4 text-sm text-destructive">
            {runAction.error instanceof Error ? runAction.error.message : "ORM action failed"}
          </CardContent>
        </Card>
      ) : null}

      {isLoading ? (
        <p className="text-sm text-muted-foreground">Scanning projects for ORMs...</p>
      ) : isError ? (
        <Card>
          <CardContent className="p-6 text-sm text-destructive">
            Failed to detect ORMs: {error instanceof Error ? error.message : "Unknown error"}
          </CardContent>
        </Card>
      ) : !siteOrms?.length ? (
        <Card>
          <CardContent className="flex flex-col items-center justify-center p-10 text-center">
            <Layers className="mb-2 h-8 w-8 text-muted-foreground" />
            <div className="text-sm font-medium">No ORM detected</div>
            <p className="mt-1 max-w-md text-xs text-muted-foreground">
              Register a site whose <span className="font-mono">package.json</span> or config uses
              Prisma, Drizzle, TypeORM, Sequelize, MikroORM, or Knex, then rescan.
            </p>
          </CardContent>
        </Card>
      ) : (
        <div className="space-y-4">
          {siteOrms.map((item) => {
            const cardKey = `${item.site_id}:${item.kind}`;
            const cardResult = result?.key === cardKey ? result.output : null;
            return (
              <Card key={cardKey}>
                <CardHeader className="space-y-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <CardTitle className="text-base">{item.site_name}</CardTitle>
                    <Badge variant="default">{ORM_LABELS[item.kind] ?? item.kind}</Badge>
                    <Badge variant={item.cli_installed ? "success" : "warning"}>
                      {item.cli_installed ? "CLI ready" : "CLI missing"}
                    </Badge>
                    {item.cli_source ? (
                      <span className="font-mono text-xs text-muted-foreground">
                        {item.cli_source}
                      </span>
                    ) : null}
                    {item.cli_version ? (
                      <span className="font-mono text-xs text-muted-foreground">
                        v{item.cli_version}
                      </span>
                    ) : null}
                    {item.faker_seeding ? <Badge variant="default">Faker seed</Badge> : null}
                  </div>
                  <p className="font-mono text-xs text-muted-foreground">{item.site_path}</p>
                </CardHeader>
                <CardContent className="space-y-4">
                  {item.config_files.length > 0 ? (
                    <div className="space-y-1">
                      <div className="text-xs font-medium uppercase tracking-wide text-muted-foreground">
                        Config
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        {item.config_files.map((file) => (
                          <Badge key={file} variant="muted" className="font-mono">
                            {file}
                          </Badge>
                        ))}
                        {item.seed_script ? (
                          <Badge variant="muted" className="font-mono">
                            script: {item.seed_script}
                          </Badge>
                        ) : null}
                      </div>
                    </div>
                  ) : null}

                  {!item.cli_installed ? (
                    <p className="text-xs text-muted-foreground">
                      No ORM CLI found. Install it in the project or from Global ORM CLIs above;
                      project seed scripts can still run.
                    </p>
                  ) : null}

                  {item.actions.length === 0 ? (
                    <p className="text-xs text-muted-foreground">
                      Detection only — run this ORM&apos;s CLI from your terminal.
                    </p>
                  ) : (
                    <div className="space-y-2">
                      {item.actions.map((action) => {
                        const actionKey = `${cardKey}:${action.id}`;
                        const isConfirming = confirming === actionKey;
                        const canRun = item.cli_installed || action.id === "run-seed";
                        return (
                          <div
                            key={action.id}
                            className="flex flex-wrap items-center justify-between gap-3 rounded-md border px-3 py-2"
                          >
                            <div>
                              <div className="text-sm font-medium">{action.label}</div>
                              <p className="text-xs text-muted-foreground">{action.description}</p>
                            </div>
                            <Button
                              size="sm"
                              variant={isConfirming ? "destructive" : "outline"}
                              disabled={!canRun || runAction.isPending}
                              aria-label={
                                isConfirming
                                  ? `Confirm ${action.label} for ${item.site_name}`
                                  : `${action.label} for ${item.site_name}`
                              }
                              onClick={() => {
                                if (action.requires_confirmation && !isConfirming) {
                                  setConfirming(actionKey);
                                  return;
                                }
                                setConfirming(null);
                                setResult(null);
                                runAction.mutate(
                                  { siteId: item.site_id, kind: item.kind, action: action.id },
                                  {
                                    onSuccess: (output) => setResult({ key: cardKey, output }),
                                  }
                                );
                              }}
                            >
                              <Play className="h-3.5 w-3.5" />
                              {isConfirming ? "Confirm" : action.label}
                            </Button>
                          </div>
                        );
                      })}
                    </div>
                  )}

                  {cardResult ? <OutputPanel output={cardResult} /> : null}
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
