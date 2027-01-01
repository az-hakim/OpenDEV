import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { Layers, Play, RefreshCw } from "lucide-react";
import type { OrmCommandOutput } from "@/bindings";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useRunOrmAction, useSiteOrms } from "@/hooks/useDashboardData";

const ORM_LABELS: Record<string, string> = {
  prisma: "Prisma",
  drizzle: "Drizzle",
  typeorm: "TypeORM",
  sequelize: "Sequelize",
  mikroorm: "MikroORM",
  knex: "Knex",
};

export function OrmToolsPage() {
  const queryClient = useQueryClient();
  const { data: siteOrms, isLoading, isError, error } = useSiteOrms();
  const runAction = useRunOrmAction();
  const [confirming, setConfirming] = useState<string | null>(null);
  const [result, setResult] = useState<{ key: string; output: OrmCommandOutput } | null>(null);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">ORM Tools</h1>
          <p className="text-sm text-muted-foreground">
            Detect project-local ORMs and run allow-listed Prisma and Drizzle CLI actions with the
            managed Node.js runtime.
          </p>
        </div>
        <Button
          variant="outline"
          size="sm"
          onClick={() => void queryClient.invalidateQueries({ queryKey: ["siteOrms"] })}
        >
          <RefreshCw className="h-3.5 w-3.5" />
          Rescan
        </Button>
      </div>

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
                    {item.cli_version ? (
                      <span className="font-mono text-xs text-muted-foreground">
                        v{item.cli_version}
                      </span>
                    ) : null}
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
                      </div>
                    </div>
                  ) : null}

                  {!item.cli_installed ? (
                    <p className="text-xs text-muted-foreground">
                      The project-local CLI is not installed. Run your package manager&apos;s
                      install in this folder to enable actions.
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
                              disabled={!item.cli_installed || runAction.isPending}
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

                  {cardResult ? (
                    <div className="space-y-2 rounded-md border bg-secondary/40 p-3">
                      <div className="flex items-center gap-2 text-xs">
                        <Badge variant={cardResult.success ? "success" : "danger"}>
                          {cardResult.success ? "Success" : "Failed"}
                        </Badge>
                        <span className="font-mono text-muted-foreground">
                          {cardResult.action}
                          {cardResult.exit_code !== null ? ` · exit ${cardResult.exit_code}` : ""}
                        </span>
                      </div>
                      {cardResult.stdout ? (
                        <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-words font-mono text-xs">
                          {cardResult.stdout}
                        </pre>
                      ) : null}
                      {cardResult.stderr ? (
                        <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-words font-mono text-xs text-destructive">
                          {cardResult.stderr}
                        </pre>
                      ) : null}
                      {!cardResult.stdout && !cardResult.stderr ? (
                        <p className="text-xs text-muted-foreground">(no output)</p>
                      ) : null}
                    </div>
                  ) : null}
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
