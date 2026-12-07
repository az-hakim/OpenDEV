import { Package, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useInstalledRuntimes } from "@/hooks/useDashboardData";

const PLANNED_CATALOG = [
  { name: "Caddy", category: "Web Server", versions: "2.9.x" },
  { name: "PHP", category: "Runtime", versions: "7.4 – 8.5" },
  { name: "Node.js", category: "Runtime", versions: "16 – 26" },
  { name: "MariaDB", category: "Database", versions: "11.4 LTS" },
  { name: "PostgreSQL", category: "Database", versions: "16 / 17" },
  { name: "Redis / Valkey", category: "Cache", versions: "7.4 / 8.0" },
  { name: "Mailpit", category: "Mail", versions: "1.21+" },
  { name: "cloudflared", category: "Tunnel", versions: "Latest" },
];

export function AppStorePage() {
  const { data: installed, isLoading, isError, error } = useInstalledRuntimes();

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">App Store</h1>
          <p className="text-sm text-muted-foreground">
            SHA-256 verified runtimes and servers installed strictly into OpenDEV's app data directory.
          </p>
        </div>
        <Badge variant="success">
          <ShieldCheck className="h-3.5 w-3.5" />
          SHA-256 Verified Manifest
        </Badge>
      </div>

      {isLoading ? (
        <p className="text-sm text-muted-foreground">Checking installed runtimes...</p>
      ) : isError ? (
        <Card>
          <CardContent className="p-6 text-sm text-destructive">
            Failed to load runtimes: {error instanceof Error ? error.message : "Unknown error"}
          </CardContent>
        </Card>
      ) : (
        <Card>
          <CardHeader>
            <CardTitle>Installed Runtimes ({(installed ?? []).length})</CardTitle>
          </CardHeader>
          <CardContent>
            {(installed ?? []).length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No runtimes installed yet. Manifest downloads activate in Milestone 2.
              </p>
            ) : (
              <div className="space-y-2">
                {(installed ?? []).map((rt) => (
                  <div
                    key={rt.id}
                    className="flex items-center justify-between rounded-md border px-3 py-2 text-sm"
                  >
                    <span className="font-medium uppercase">
                      {rt.kind} {rt.version}
                    </span>
                    <span className="font-mono text-xs text-muted-foreground">
                      {rt.install_path}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      )}

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {PLANNED_CATALOG.map((item) => (
          <Card key={item.name}>
            <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-2">
              <CardTitle>{item.name}</CardTitle>
              <Package className="h-4 w-4 text-muted-foreground" />
            </CardHeader>
            <CardContent className="space-y-2">
              <div className="text-xs text-muted-foreground">{item.category}</div>
              <Badge variant="muted">{item.versions}</Badge>
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}
