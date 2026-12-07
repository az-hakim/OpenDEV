import { FolderOpen, Play, Shield, Stethoscope } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  useAppInfo,
  useConfigDoctor,
  useSettings,
  useSettingsActions,
} from "@/hooks/useDashboardData";

export function SystemPage() {
  const { data: appInfo, isLoading: loadingInfo } = useAppInfo();
  const { data: settings, isLoading: loadingSettings } = useSettings();
  const { saveSettings } = useSettingsActions();
  const doctor = useConfigDoctor();

  if (loadingInfo || loadingSettings) {
    return (
      <div className="space-y-4">
        <h1 className="text-2xl font-semibold tracking-tight">System</h1>
        <p className="text-sm text-muted-foreground">Loading system settings...</p>
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">System</h1>
        <p className="text-sm text-muted-foreground">
          Application paths, Conflict Guard rollback behavior, and local privileges.
        </p>
      </div>

      <div className="grid gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <FolderOpen className="h-4 w-4" />
              Resolved Directories
            </CardTitle>
            <CardDescription>OS-native locations resolved via directories crate</CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div>
              <div className="font-medium text-muted-foreground">Data Directory</div>
              <div className="mt-0.5 rounded bg-secondary p-2 font-mono break-all">
                {appInfo?.data_dir}
              </div>
            </div>
            <div>
              <div className="font-medium text-muted-foreground">Config Directory</div>
              <div className="mt-0.5 rounded bg-secondary p-2 font-mono break-all">
                {appInfo?.config_dir}
              </div>
            </div>
            <div>
              <div className="font-medium text-muted-foreground">SQLite Database</div>
              <div className="mt-0.5 rounded bg-secondary p-2 font-mono break-all">
                {appInfo?.db_path}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <Shield className="h-4 w-4" />
              Behavior & Security
            </CardTitle>
            <CardDescription>Preferences persisted in SQLite</CardDescription>
          </CardHeader>
          <CardContent className="space-y-4 text-sm">
            {settings ? (
              <>
                <label className="flex cursor-pointer items-center justify-between gap-4">
                  <span>Restore stopped conflicting services on exit</span>
                  <input
                    type="checkbox"
                    checked={settings.restore_conflicts_on_exit}
                    onChange={(e) =>
                      saveSettings.mutate({
                        ...settings,
                        restore_conflicts_on_exit: e.target.checked,
                      })
                    }
                  />
                </label>

                <label className="flex cursor-pointer items-center justify-between gap-4">
                  <span>Auto-start enabled services when OpenDEV opens</span>
                  <input
                    type="checkbox"
                    checked={settings.auto_start_services}
                    onChange={(e) =>
                      saveSettings.mutate({
                        ...settings,
                        auto_start_services: e.target.checked,
                      })
                    }
                  />
                </label>

                <div className="flex items-center justify-between pt-2">
                  <span className="text-muted-foreground">Default local TLD</span>
                  <Badge variant="muted" className="font-mono">
                    .{settings.default_tld}
                  </Badge>
                </div>
              </>
            ) : null}
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Stethoscope className="h-4 w-4" />
            Config Doctor
          </CardTitle>
          <CardDescription>
            Checks site roots, local DNS, proxy upstreams, and installed runtimes
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-3">
          <Button
            size="sm"
            variant="outline"
            onClick={() => doctor.mutate()}
            disabled={doctor.isPending}
          >
            <Play className="h-3.5 w-3.5" />
            {doctor.isPending ? "Running checks..." : "Run checks"}
          </Button>

          {doctor.isError ? (
            <p className="text-sm text-destructive">
              {doctor.error instanceof Error ? doctor.error.message : "Doctor failed"}
            </p>
          ) : null}

          {doctor.data?.length ? (
            <div className="space-y-2">
              {doctor.data.map((finding) => (
                <div key={finding.id} className="rounded-md border px-3 py-2 text-sm">
                  <div className="flex flex-wrap items-center gap-2">
                    <Badge
                      variant={
                        finding.severity === "ok"
                          ? "success"
                          : finding.severity === "warning"
                            ? "warning"
                            : "danger"
                      }
                    >
                      {finding.severity}
                    </Badge>
                    <span className="font-medium">{finding.title}</span>
                  </div>
                  <p className="mt-1 break-all font-mono text-xs text-muted-foreground">
                    {finding.detail}
                  </p>
                </div>
              ))}
            </div>
          ) : null}
        </CardContent>
      </Card>
    </div>
  );
}
