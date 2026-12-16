import { Database } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useDatabaseConnections } from "@/hooks/useDashboardData";

export function DatabasesPage() {
  const { data: connections, isLoading, isError, error } = useDatabaseConnections();

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Databases</h1>
        <p className="text-sm text-muted-foreground">
          Localhost database endpoints and quick-connect strings for the bundled engines.
        </p>
      </div>

      {isLoading ? (
        <p className="text-sm text-muted-foreground">Loading database profiles...</p>
      ) : isError ? (
        <Card>
          <CardContent className="p-6 text-sm text-destructive">
            Failed to load database info: {error instanceof Error ? error.message : "Unknown error"}
          </CardContent>
        </Card>
      ) : (connections ?? []).length === 0 ? (
        <Card>
          <CardContent className="p-6 text-sm text-muted-foreground">
            No database profiles configured.
          </CardContent>
        </Card>
      ) : (
        <div className="grid gap-4 md:grid-cols-3">
          {(connections ?? []).map((conn) => (
            <Card key={conn.engine}>
              <CardHeader className="flex flex-row items-center justify-between space-y-0">
                <CardTitle className="uppercase">{conn.engine}</CardTitle>
                <Database className="h-4 w-4 text-muted-foreground" />
              </CardHeader>
              <CardContent className="space-y-2 text-sm">
                <div className="flex justify-between">
                  <span className="text-muted-foreground">Host</span>
                  <Badge variant="muted" className="font-mono">
                    {conn.host}:{conn.port}
                  </Badge>
                </div>
                {conn.username ? (
                  <div className="flex justify-between">
                    <span className="text-muted-foreground">User</span>
                    <span className="font-mono text-xs">{conn.username}</span>
                  </div>
                ) : null}
                <div className="rounded-md bg-secondary p-2 font-mono text-xs break-all">
                  {conn.uri}
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
