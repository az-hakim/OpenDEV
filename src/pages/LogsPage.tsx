import { ScrollText } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useRecentLogs } from "@/hooks/useDashboardData";
import { cn } from "@/lib/utils";
import { useUiStore } from "@/store/uiStore";

export function LogsPage() {
  const { logServiceFilter, setLogServiceFilter, searchQuery } = useUiStore();
  const { data: logs, isLoading, isError, error } = useRecentLogs(logServiceFilter);

  const visibleLogs = (logs ?? []).filter((entry) =>
    searchQuery
      ? entry.message.toLowerCase().includes(searchQuery.toLowerCase()) ||
        entry.service_id.toLowerCase().includes(searchQuery.toLowerCase())
      : true
  );

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Logs</h1>
          <p className="text-sm text-muted-foreground">
            Real-time stdout, stderr, and supervisor lifecycle stream.
          </p>
        </div>
        {logServiceFilter ? (
          <Button
            variant="outline"
            size="sm"
            onClick={() => setLogServiceFilter(null)}
          >
            Showing: {logServiceFilter} (Clear filter)
          </Button>
        ) : null}
      </div>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-3">
          <CardTitle className="flex items-center gap-2">
            <ScrollText className="h-4 w-4" />
            Live Tail
          </CardTitle>
          <Badge variant="muted">{visibleLogs.length} lines</Badge>
        </CardHeader>
        <CardContent>
          {isLoading ? (
            <p className="text-sm text-muted-foreground">Loading logs...</p>
          ) : isError ? (
            <p className="text-sm text-destructive">
              Failed to read logs: {error instanceof Error ? error.message : "Unknown error"}
            </p>
          ) : visibleLogs.length === 0 ? (
            <div className="rounded-md border border-dashed p-8 text-center text-sm text-muted-foreground">
              No log lines captured yet. Start a service or probe from the Services tab.
            </div>
          ) : (
            <div className="max-h-[460px] space-y-1 overflow-y-auto rounded-md bg-secondary/50 p-3 font-mono text-xs">
              {visibleLogs.map((line, idx) => (
                <div key={`${line.timestamp}-${idx}`} className="flex gap-2">
                  <span className="shrink-0 text-muted-foreground">
                    {line.timestamp.slice(11, 19)}
                  </span>
                  <span className="shrink-0 font-semibold text-primary">
                    [{line.service_id}]
                  </span>
                  <span
                    className={cn(
                      "break-all",
                      line.level === "error"
                        ? "text-rose-400"
                        : line.level === "warn"
                          ? "text-amber-400"
                          : "text-foreground"
                    )}
                  >
                    {line.message}
                  </span>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
