import { useState, type FormEvent } from "react";
import { Plus, Trash2, Waypoints } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useProxyActions, useProxyRoutes } from "@/hooks/useDashboardData";

export function ProxyPage() {
  const { data: routes, isLoading, isError, error } = useProxyRoutes();
  const { saveRoute, deleteRoute } = useProxyActions();

  const [domain, setDomain] = useState("");
  const [upstream, setUpstream] = useState("http://127.0.0.1:3000");
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (!domain.trim() || !upstream.trim()) return;
    saveRoute.mutate(
      { domain: domain.trim(), upstream: upstream.trim() },
      { onSuccess: () => setDomain("") }
    );
  };

  const mutationError = saveRoute.error ?? deleteRoute.error;

  const handleDelete = (routeId: string) => {
    if (confirmDelete !== routeId) {
      setConfirmDelete(routeId);
      return;
    }
    setConfirmDelete(null);
    deleteRoute.mutate(routeId);
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Reverse Proxy</h1>
        <p className="text-sm text-muted-foreground">
          Route a local <span className="font-mono">*.test</span> domain to any localhost HTTP
          server, whatever the stack: Go, Python, Ruby, .NET, a container.
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Add Route</CardTitle>
        </CardHeader>
        <CardContent>
          <form onSubmit={handleSubmit} className="grid gap-3 md:grid-cols-3">
            <input
              type="text"
              value={domain}
              onChange={(e) => setDomain(e.target.value)}
              placeholder="api.test"
              aria-label="Route domain"
              className="h-9 rounded-md border border-input bg-background px-3 text-sm"
              required
            />
            <input
              type="text"
              value={upstream}
              onChange={(e) => setUpstream(e.target.value)}
              placeholder="http://127.0.0.1:3000"
              aria-label="Upstream origin"
              className="h-9 rounded-md border border-input bg-background px-3 text-sm"
              required
            />
            <Button type="submit" size="sm" disabled={saveRoute.isPending}>
              <Plus className="h-4 w-4" />
              Save Route
            </Button>
          </form>
          {mutationError ? (
            <p className="mt-3 text-sm text-destructive">
              {mutationError instanceof Error ? mutationError.message : "Route update failed"}
            </p>
          ) : null}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Routes ({(routes ?? []).length})</CardTitle>
        </CardHeader>
        <CardContent className="space-y-2">
          {isLoading ? (
            <p className="text-sm text-muted-foreground">Loading routes...</p>
          ) : isError ? (
            <p className="text-sm text-destructive">
              Failed to load routes: {error instanceof Error ? error.message : "Unknown error"}
            </p>
          ) : (routes ?? []).length === 0 ? (
            <div className="flex flex-col items-center justify-center p-8 text-center">
              <Waypoints className="mb-2 h-8 w-8 text-muted-foreground" />
              <div className="text-sm font-medium">No proxy routes yet</div>
              <p className="mt-1 text-xs text-muted-foreground">
                Add one above to serve a non-PHP/Node app on a nice domain.
              </p>
            </div>
          ) : (
            (routes ?? []).map((route) => (
              <div
                key={route.id}
                className="flex flex-wrap items-center justify-between gap-3 rounded-md border px-3 py-2 text-sm"
              >
                <div className="flex items-center gap-2">
                  <Badge variant="default" className="font-mono">
                    {route.domain}
                  </Badge>
                  <span className="text-muted-foreground">→</span>
                  <span className="font-mono text-xs text-muted-foreground">{route.upstream}</span>
                </div>
                <Button
                  variant={confirmDelete === route.id ? "destructive" : "ghost"}
                  size={confirmDelete === route.id ? "sm" : "icon"}
                  aria-label={
                    confirmDelete === route.id
                      ? `Confirm delete route ${route.domain}`
                      : `Delete route ${route.domain}`
                  }
                  disabled={deleteRoute.isPending}
                  onClick={() => handleDelete(route.id)}
                >
                  <Trash2 className="h-4 w-4" />
                  {confirmDelete === route.id ? "Confirm" : null}
                </Button>
              </div>
            ))
          )}
        </CardContent>
      </Card>
    </div>
  );
}
