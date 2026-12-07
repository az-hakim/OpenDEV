import { useState, type FormEvent } from "react";
import { Globe, Lock, Plus, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useSiteActions, useSites } from "@/hooks/useDashboardData";
import { useUiStore } from "@/store/uiStore";

export function SitesPage() {
  const { searchQuery } = useUiStore();
  const { data: sites, isLoading, isError, error } = useSites();
  const { createSite, deleteSite } = useSiteActions();

  const [name, setName] = useState("");
  const [path, setPath] = useState("");
  const [documentRoot, setDocumentRoot] = useState("public");
  const [httpsEnabled, setHttpsEnabled] = useState(true);

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !path.trim()) return;
    createSite.mutate(
      {
        name: name.trim(),
        domain: "",
        path: path.trim(),
        document_root: documentRoot.trim() || ".",
        php_version: "8.3",
        node_version: null,
        https_enabled: httpsEnabled,
      },
      {
        onSuccess: () => {
          setName("");
          setPath("");
        },
      }
    );
  };

  const filtered = (sites ?? []).filter(
    (s) =>
      s.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      s.domain.toLowerCase().includes(searchQuery.toLowerCase())
  );

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Sites</h1>
        <p className="text-sm text-muted-foreground">
          Serve local projects on <span className="font-mono">*.test</span> domains with per-site PHP, Node.js, and HTTPS.
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Add Site</CardTitle>
        </CardHeader>
        <CardContent>
          <form onSubmit={handleSubmit} className="grid gap-3 md:grid-cols-4">
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Site name (e.g. storefront)"
              aria-label="Site name"
              className="h-9 rounded-md border border-input bg-background px-3 text-sm"
              required
            />
            <input
              type="text"
              value={path}
              onChange={(e) => setPath(e.target.value)}
              placeholder="Project folder path"
              aria-label="Project folder path"
              className="h-9 rounded-md border border-input bg-background px-3 text-sm"
              required
            />
            <input
              type="text"
              value={documentRoot}
              onChange={(e) => setDocumentRoot(e.target.value)}
              placeholder="Document root (public)"
              aria-label="Document root"
              className="h-9 rounded-md border border-input bg-background px-3 text-sm"
            />
            <div className="flex items-center justify-between gap-2">
              <label className="flex items-center gap-2 text-xs text-muted-foreground">
                <input
                  type="checkbox"
                  checked={httpsEnabled}
                  onChange={(e) => setHttpsEnabled(e.target.checked)}
                />
                HTTPS
              </label>
              <Button type="submit" size="sm" disabled={createSite.isPending}>
                <Plus className="h-4 w-4" />
                Add Site
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>

      {isLoading ? (
        <p className="text-sm text-muted-foreground">Loading sites...</p>
      ) : isError ? (
        <Card>
          <CardContent className="p-6 text-sm text-destructive">
            Failed to load sites: {error instanceof Error ? error.message : "Unknown error"}
          </CardContent>
        </Card>
      ) : filtered.length === 0 ? (
        <Card>
          <CardContent className="flex flex-col items-center justify-center p-10 text-center">
            <Globe className="mb-2 h-8 w-8 text-muted-foreground" />
            <div className="text-sm font-medium">No sites configured yet</div>
            <p className="mt-1 text-xs text-muted-foreground">
              Add a project folder above to generate a local <span className="font-mono">.test</span> site.
            </p>
          </CardContent>
        </Card>
      ) : (
        <div className="space-y-3">
          {filtered.map((site) => (
            <Card key={site.id}>
              <CardContent className="flex flex-wrap items-center justify-between gap-4 p-4">
                <div className="space-y-1">
                  <div className="flex items-center gap-2">
                    <span className="font-medium">{site.name}</span>
                    <Badge variant="default" className="font-mono">
                      {site.https_enabled ? (
                        <Lock className="h-3 w-3" />
                      ) : null}
                      {site.domain}
                    </Badge>
                    {site.php_version ? (
                      <Badge variant="muted">PHP {site.php_version}</Badge>
                    ) : null}
                  </div>
                  <p className="font-mono text-xs text-muted-foreground">
                    {site.path} ({site.document_root})
                  </p>
                </div>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={`Delete ${site.name}`}
                  onClick={() => deleteSite.mutate(site.id)}
                >
                  <Trash2 className="h-4 w-4 text-destructive" />
                </Button>
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
