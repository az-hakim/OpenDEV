import { useState } from "react";
import { Network, RefreshCw, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useListeningPorts, usePortActions } from "@/hooks/useDashboardData";
import { useUiStore } from "@/store/uiStore";

export function PortsPage() {
  const { searchQuery } = useUiStore();
  const { data: ports, isLoading, isError, error, isFetching, refetch } = useListeningPorts();
  const { killProcess } = usePortActions();
  const [confirmPid, setConfirmPid] = useState<number | null>(null);

  const handleKill = (pid: number) => {
    if (confirmPid !== pid) {
      setConfirmPid(pid);
      return;
    }
    setConfirmPid(null);
    killProcess.mutate(pid);
  };

  const filtered = (ports ?? []).filter((entry) => {
    const query = searchQuery.toLowerCase();
    const name = entry.process_name?.toLowerCase() ?? "";
    return String(entry.port).includes(query) || name.includes(query);
  });

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Ports</h1>
          <p className="text-sm text-muted-foreground">
            Live view of every TCP listener on this machine. Kill a listener to free its port.
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => refetch()} disabled={isFetching}>
          <RefreshCw className="h-3.5 w-3.5" />
          Refresh
        </Button>
      </div>

      {isError ? (
        <Card>
          <CardContent className="p-4 text-sm text-destructive">
            Failed to scan ports: {error instanceof Error ? error.message : "Unknown error"}
          </CardContent>
        </Card>
      ) : null}

      <Card>
        <CardHeader>
          <CardTitle>TCP listeners ({filtered.length})</CardTitle>
        </CardHeader>
        <CardContent className="p-0">
          {isLoading ? (
            <p className="p-4 text-sm text-muted-foreground">Scanning sockets...</p>
          ) : filtered.length === 0 ? (
            <div className="flex flex-col items-center justify-center p-10 text-center">
              <Network className="mb-2 h-8 w-8 text-muted-foreground" />
              <div className="text-sm font-medium">No listening ports found</div>
            </div>
          ) : (
            <table className="w-full text-sm">
              <thead>
                <tr className="border-b text-left text-xs uppercase text-muted-foreground">
                  <th className="px-4 py-2 font-medium">Port</th>
                  <th className="px-4 py-2 font-medium">Address</th>
                  <th className="px-4 py-2 font-medium">Process</th>
                  <th className="px-4 py-2 font-medium">PID</th>
                  <th className="px-4 py-2 font-medium" />
                </tr>
              </thead>
              <tbody>
                {filtered.map((entry) => (
                  <tr key={`${entry.address}:${entry.port}`} className="border-b last:border-0">
                    <td className="px-4 py-2">
                      <Badge variant="muted" className="font-mono">
                        {entry.port}
                      </Badge>
                    </td>
                    <td className="px-4 py-2 font-mono text-xs text-muted-foreground">
                      {entry.address}
                    </td>
                    <td className="px-4 py-2">{entry.process_name ?? "unknown"}</td>
                    <td className="px-4 py-2 font-mono text-xs">{entry.pid ?? "-"}</td>
                    <td className="px-4 py-2 text-right">
                      {entry.pid === null ? null : (
                        <Button
                          variant={confirmPid === entry.pid ? "destructive" : "ghost"}
                          size="sm"
                          disabled={killProcess.isPending}
                          onClick={() => handleKill(entry.pid as number)}
                          aria-label={`Kill process on port ${entry.port}`}
                        >
                          <XCircle className="h-3.5 w-3.5" />
                          {confirmPid === entry.pid ? "Confirm kill" : "Kill"}
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </CardContent>
      </Card>

      {killProcess.isError ? (
        <p className="text-sm text-destructive">
          {killProcess.error instanceof Error
            ? killProcess.error.message
            : "Failed to terminate the process"}
        </p>
      ) : null}
    </div>
  );
}
