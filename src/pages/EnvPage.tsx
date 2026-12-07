import { useEffect, useState } from "react";
import { FileText, Plus, Save, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { useSaveSiteEnv, useSiteEnv, useSites } from "@/hooks/useDashboardData";

type Row = { key: string; value: string };

export function EnvPage() {
  const { data: sites, isLoading } = useSites();
  const [siteId, setSiteId] = useState<string | null>(null);
  const [rows, setRows] = useState<Row[]>([]);

  const activeSiteId = siteId ?? sites?.[0]?.id ?? null;
  const { data: env, isLoading: loadingEnv, error } = useSiteEnv(activeSiteId);
  const save = useSaveSiteEnv();

  useEffect(() => {
    setRows((env?.variables ?? []).map(({ key, value }) => ({ key, value })));
  }, [env]);

  const updateRow = (index: number, patch: Partial<Row>) => {
    setRows((current) =>
      current.map((row, i) => (i === index ? { ...row, ...patch } : row))
    );
  };

  const submit = () => {
    if (!activeSiteId) return;
    const variables = rows
      .map(({ key, value }) => ({ key: key.trim(), value }))
      .filter((row) => row.key.length > 0);
    save.mutate({ siteId: activeSiteId, variables });
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Environment</h1>
        <p className="text-sm text-muted-foreground">
          Edit a site&apos;s <span className="font-mono">.env</span> file. Comments and
          untouched lines stay as they are; removing a row removes the variable.
        </p>
      </div>

      {isLoading ? (
        <p className="text-sm text-muted-foreground">Loading sites...</p>
      ) : !sites?.length ? (
        <Card>
          <CardContent className="p-6 text-sm text-muted-foreground">
            Add a site first, then come back to edit its environment file.
          </CardContent>
        </Card>
      ) : (
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <FileText className="h-4 w-4" />
              .env
            </CardTitle>
            <CardDescription>
              {env ? (
                <span className="font-mono text-xs">{env.path}</span>
              ) : (
                "Choose a site to read its environment file."
              )}
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <label className="flex flex-wrap items-center gap-2 text-sm">
              <span className="text-muted-foreground">Site</span>
              <select
                value={activeSiteId ?? ""}
                onChange={(e) => setSiteId(e.target.value)}
                aria-label="Site"
                className="h-9 rounded-md border border-input bg-background px-3 text-sm"
              >
                {sites.map((site) => (
                  <option key={site.id} value={site.id}>
                    {site.name} ({site.domain})
                  </option>
                ))}
              </select>
              {env ? (
                <Badge variant="muted">{env.exists ? "on disk" : "new file"}</Badge>
              ) : null}
            </label>

            {loadingEnv ? (
              <p className="text-sm text-muted-foreground">Reading .env...</p>
            ) : error ? (
              <p className="text-sm text-destructive">
                {error instanceof Error ? error.message : "Could not read .env"}
              </p>
            ) : (
              <>
                <div className="space-y-2">
                  {rows.length === 0 ? (
                    <p className="text-xs text-muted-foreground">
                      No variables yet. Add the first one below.
                    </p>
                  ) : null}
                  {rows.map((row, index) => (
                    <div key={index} className="flex flex-wrap gap-2">
                      <input
                        type="text"
                        value={row.key}
                        onChange={(e) => updateRow(index, { key: e.target.value })}
                        placeholder="APP_ENV"
                        aria-label={`Variable name ${index + 1}`}
                        className="h-9 w-48 rounded-md border border-input bg-background px-3 font-mono text-sm"
                      />
                      <input
                        type="text"
                        value={row.value}
                        onChange={(e) => updateRow(index, { value: e.target.value })}
                        placeholder="local"
                        aria-label={`Variable value ${index + 1}`}
                        className="h-9 min-w-0 flex-1 rounded-md border border-input bg-background px-3 font-mono text-sm"
                      />
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Remove variable ${index + 1}`}
                        onClick={() => setRows((current) => current.filter((_, i) => i !== index))}
                      >
                        <Trash2 className="h-4 w-4 text-destructive" />
                      </Button>
                    </div>
                  ))}
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => setRows((current) => [...current, { key: "", value: "" }])}
                  >
                    <Plus className="h-3.5 w-3.5" />
                    Add variable
                  </Button>
                  <Button size="sm" onClick={submit} disabled={save.isPending}>
                    <Save className="h-3.5 w-3.5" />
                    Save .env
                  </Button>
                </div>

                {save.isSuccess ? (
                  <p className="text-xs text-muted-foreground">
                    Saved {save.data.variables.length} variables to{" "}
                    <span className="font-mono">{save.data.path}</span>
                  </p>
                ) : null}
                {save.error ? (
                  <p className="text-sm text-destructive">
                    {save.error instanceof Error ? save.error.message : "Save failed"}
                  </p>
                ) : null}
              </>
            )}
          </CardContent>
        </Card>
      )}
    </div>
  );
}
