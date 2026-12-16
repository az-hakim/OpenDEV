import { useNavigate } from "react-router-dom";
import { Play, ScrollText, Square } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useServiceActions, useServices } from "@/hooks/useDashboardData";
import { useUiStore } from "@/store/uiStore";

export function ServicesPage() {
  const navigate = useNavigate();
  const { searchQuery, setLogServiceFilter } = useUiStore();
  const { data: services, isLoading, isError, error } = useServices();
  const { toggleAutoStart, startService, stopService } = useServiceActions();

  const filtered = (services ?? []).filter((svc) =>
    svc.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
    svc.id.toLowerCase().includes(searchQuery.toLowerCase())
  );

  const actionError = startService.error ?? stopService.error ?? toggleAutoStart.error;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Services</h1>
        <p className="text-sm text-muted-foreground">
          Manage local servers bound to 127.0.0.1 with process-group supervision and log capture.
        </p>
      </div>

      {actionError ? (
        <p className="text-sm text-destructive">
          {actionError instanceof Error ? actionError.message : "Service action failed"}
        </p>
      ) : null}

      {isLoading ? (
        <p className="text-sm text-muted-foreground">Loading services...</p>
      ) : isError ? (
        <Card>
          <CardContent className="p-6 text-sm text-destructive">
            Failed to load services: {error instanceof Error ? error.message : "Unknown error"}
          </CardContent>
        </Card>
      ) : filtered.length === 0 ? (
        <Card>
          <CardContent className="p-6 text-sm text-muted-foreground">
            No services match your filter.
          </CardContent>
        </Card>
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {filtered.map((svc) => {
            const isRunning = svc.status === "running" || svc.status === "starting";
            return (
              <Card key={svc.id}>
                <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-3">
                  <div>
                    <CardTitle>{svc.name}</CardTitle>
                    <p className="mt-1 text-xs text-muted-foreground">
                      127.0.0.1:{svc.port}
                      {svc.pid ? ` · PID ${svc.pid}` : ""}
                      {svc.version ? ` · v${svc.version}` : ""}
                    </p>
                  </div>
                  <Badge
                    variant={
                      isRunning
                        ? "success"
                        : svc.status === "error"
                          ? "danger"
                          : "muted"
                    }
                  >
                    {svc.status.replace("_", " ")}
                  </Badge>
                </CardHeader>
                <CardContent className="flex flex-wrap items-center justify-between gap-2">
                  <label className="flex cursor-pointer items-center gap-2 text-xs text-muted-foreground">
                    <input
                      type="checkbox"
                      checked={svc.auto_start}
                      onChange={(e) =>
                        toggleAutoStart.mutate({
                          serviceId: svc.id,
                          autoStart: e.target.checked,
                        })
                      }
                      className="rounded border-input"
                    />
                    Auto-start
                  </label>

                  <div className="flex items-center gap-2">
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => {
                        setLogServiceFilter(svc.id);
                        navigate("/logs");
                      }}
                    >
                      <ScrollText className="h-3.5 w-3.5" />
                      Logs
                    </Button>

                    {isRunning ? (
                      <Button
                        variant="destructive"
                        size="sm"
                        disabled={stopService.isPending}
                        onClick={() => stopService.mutate(svc.id)}
                      >
                        <Square className="h-3.5 w-3.5" />
                        Stop
                      </Button>
                    ) : (
                      <Button
                        size="sm"
                        disabled={startService.isPending || svc.status === "not_installed"}
                        onClick={() => startService.mutate(svc.id)}
                        title={
                          svc.status === "not_installed"
                            ? "Install this runtime from the App Store first"
                            : undefined
                        }
                      >
                        <Play className="h-3.5 w-3.5" />
                        Start
                      </Button>
                    )}
                  </div>
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
