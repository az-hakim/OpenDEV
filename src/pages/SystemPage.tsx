import { FolderOpen, Shield } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { useAppInfo, useSettings, useSettingsActions } from "@/hooks/useDashboardData";

export function SystemPage() {
  const { data: appInfo, isLoading: loadingInfo } = useAppInfo();
  const { data: settings, isLoading: loadingSettings } = useSettings();
  const { saveSettings } = useSettingsActions();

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
    </div>
  );
}
