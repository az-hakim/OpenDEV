import { useEffect, useState } from "react";
import { Activity, Cpu, HardDrive, MemoryStick, Server } from "lucide-react";
import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { Badge } from "@/components/ui/badge";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { useServices, useSystemHealth } from "@/hooks/useDashboardData";

interface TelemetryPoint {
  time: string;
  cpu: number;
  ram: number;
}

function formatUptime(secs: number): string {
  const hrs = Math.floor(secs / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  if (hrs > 24) {
    const days = Math.floor(hrs / 24);
    return `${days}d ${hrs % 24}h`;
  }
  return `${hrs}h ${mins}m`;
}

export function OverviewPage() {
  const { data: health, isLoading, isError, error } = useSystemHealth();
  const { data: services } = useServices();
  const [history, setHistory] = useState<TelemetryPoint[]>([]);

  useEffect(() => {
    if (!health) return;
    const ramPct =
      health.memory_total_mb > 0
        ? Math.round((health.memory_used_mb / health.memory_total_mb) * 100)
        : 0;
    const label = new Date().toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });
    setHistory((prev) => [
      ...prev.slice(-19),
      { time: label, cpu: Math.round(health.cpu_usage_percent), ram: ramPct },
    ]);
  }, [health]);

  if (isLoading) {
    return (
      <div className="space-y-4">
        <h1 className="text-2xl font-semibold tracking-tight">Overview</h1>
        <p className="text-sm text-muted-foreground">Loading host telemetry...</p>
      </div>
    );
  }

  if (isError || !health) {
    return (
      <div className="space-y-4">
        <h1 className="text-2xl font-semibold tracking-tight">Overview</h1>
        <Card>
          <CardContent className="p-6 text-sm text-destructive">
            Failed to load system health:{" "}
            {error instanceof Error ? error.message : "Unknown error"}
          </CardContent>
        </Card>
      </div>
    );
  }

  const memPct =
    health.memory_total_mb > 0
      ? Math.round((health.memory_used_mb / health.memory_total_mb) * 100)
      : 0;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Overview</h1>
          <p className="text-sm text-muted-foreground">
            {health.os_name} ({health.arch}) &middot; Uptime{" "}
            {formatUptime(health.uptime_secs)}
          </p>
        </div>
        <Badge variant={health.health_score >= 80 ? "success" : "warning"}>
          <Activity className="h-3.5 w-3.5" />
          <span>System Score: {health.health_score}/100</span>
        </Badge>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-sm font-medium">CPU Usage</CardTitle>
            <Cpu className="h-4 w-4 text-muted-foreground" />
          </CardHeader>
          <CardContent>
            <div className="text-2xl font-bold">
              {health.cpu_usage_percent.toFixed(1)}%
            </div>
            <p className="text-xs text-muted-foreground">Host processor load</p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-sm font-medium">Memory</CardTitle>
            <MemoryStick className="h-4 w-4 text-muted-foreground" />
          </CardHeader>
          <CardContent>
            <div className="text-2xl font-bold">{memPct}%</div>
            <p className="text-xs text-muted-foreground">
              {health.memory_used_mb} / {health.memory_total_mb} MiB
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-sm font-medium">Disk</CardTitle>
            <HardDrive className="h-4 w-4 text-muted-foreground" />
          </CardHeader>
          <CardContent>
            <div className="text-2xl font-bold">{health.disk_used_gb} GB</div>
            <p className="text-xs text-muted-foreground">
              of {health.disk_total_gb} GB primary volume
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <CardTitle className="text-sm font-medium">Services</CardTitle>
            <Server className="h-4 w-4 text-muted-foreground" />
          </CardHeader>
          <CardContent>
            <div className="text-2xl font-bold">
              {health.running_services} active
            </div>
            <p className="text-xs text-muted-foreground">
              {health.stopped_services} stopped &middot;{" "}
              {health.not_installed_services} not installed
            </p>
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-4 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>Resource Usage</CardTitle>
            <CardDescription>
              Live CPU and memory utilization sampled every 4 seconds
            </CardDescription>
          </CardHeader>
          <CardContent className="h-64">
            {history.length === 0 ? (
              <div className="flex h-full items-center justify-center text-sm text-muted-foreground">
                Collecting telemetry samples...
              </div>
            ) : (
              <ResponsiveContainer width="100%" height="100%">
                <AreaChart data={history}>
                  <CartesianGrid strokeDasharray="3 3" opacity={0.15} />
                  <XAxis dataKey="time" fontSize={11} />
                  <YAxis domain={[0, 100]} fontSize={11} unit="%" />
                  <Tooltip />
                  <Area
                    type="monotone"
                    dataKey="cpu"
                    name="CPU %"
                    stroke="#3b82f6"
                    fill="#3b82f6"
                    fillOpacity={0.2}
                  />
                  <Area
                    type="monotone"
                    dataKey="ram"
                    name="RAM %"
                    stroke="#10b981"
                    fill="#10b981"
                    fillOpacity={0.15}
                  />
                </AreaChart>
              </ResponsiveContainer>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Managed Stack</CardTitle>
            <CardDescription>Core services registered in OpenDEV</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2.5">
            {(services ?? []).length === 0 ? (
              <p className="text-sm text-muted-foreground">No services registered.</p>
            ) : (
              (services ?? []).map((svc) => (
                <div
                  key={svc.id}
                  className="flex items-center justify-between rounded-md border px-3 py-2 text-sm"
                >
                  <div>
                    <div className="font-medium">{svc.name}</div>
                    <div className="text-xs text-muted-foreground">
                      127.0.0.1:{svc.port}
                    </div>
                  </div>
                  <Badge
                    variant={
                      svc.status === "running"
                        ? "success"
                        : svc.status === "error"
                          ? "danger"
                          : "muted"
                    }
                  >
                    {svc.status.replace("_", " ")}
                  </Badge>
                </div>
              ))
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
