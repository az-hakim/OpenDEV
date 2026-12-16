import { useState } from "react";
import { Archive, RotateCcw, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  useSiteSnapshots,
  useSites,
  useSnapshotActions,
} from "@/hooks/useDashboardData";

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${bytes} B`;
}

export function SnapshotsPage() {
  const { data: sites, isLoading: loadingSites } = useSites();
  const { data: snapshots, isLoading, error } = useSiteSnapshots();
  const { create, remove, restore } = useSnapshotActions();

  const [siteId, setSiteId] = useState<string | null>(null);
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  const activeSiteId = siteId ?? sites?.[0]?.id ?? "";

  const handleRestore = (id: string) => {
    if (confirmId !== id) {
      setConfirmId(id);
      return;
    }
    setConfirmId(null);
    restore.mutate(id);
  };

  const handleDelete = (id: string) => {
    if (confirmDelete !== id) {
      setConfirmDelete(id);
      return;
    }
    setConfirmDelete(null);
    remove.mutate(id);
  };

  const actionError = create.error ?? remove.error ?? restore.error;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Snapshots</h1>
        <p className="text-sm text-muted-foreground">
          Zip a site folder before risky changes and restore it later.{" "}
          <span className="font-mono">node_modules</span>,{" "}
          <span className="font-mono">vendor</span>, and{" "}
          <span className="font-mono">.git</span> are skipped; restoring overwrites files
          that changed since the snapshot.
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Archive className="h-4 w-4" />
            Take a snapshot
          </CardTitle>
          <CardDescription>Stored under OpenDEV&apos;s backups folder.</CardDescription>
        </CardHeader>
        <CardContent className="flex flex-wrap items-center gap-2">
          {loadingSites ? (
            <p className="text-sm text-muted-foreground">Loading sites...</p>
          ) : !sites?.length ? (
            <p className="text-sm text-muted-foreground">
              Add a site first, then snapshot it here.
            </p>
          ) : (
            <>
              <select
                value={activeSiteId}
                onChange={(e) => setSiteId(e.target.value)}
                aria-label="Site"
                className="h-9 rounded-md border border-input bg-background px-3 text-sm"
              >
                {sites.map((site) => (
                  <option key={site.id} value={site.id}>
                    {site.name} ({site.domain})
                  </option>
                ))}
              </select>
              <Button
                size="sm"
                onClick={() => create.mutate(activeSiteId)}
                disabled={!activeSiteId || create.isPending}
              >
                <Archive className="h-3.5 w-3.5" />
                Snapshot
              </Button>
            </>
          )}
        </CardContent>
      </Card>

      {actionError ? (
        <p className="text-sm text-destructive">
          {actionError instanceof Error ? actionError.message : "Snapshot action failed"}
        </p>
      ) : null}

      {restore.data ? (
        <p className="text-xs text-muted-foreground">
          Restored {restore.data.files} files ({formatBytes(restore.data.bytes)}).
        </p>
      ) : null}

      {isLoading ? (
        <p className="text-sm text-muted-foreground">Loading snapshots...</p>
      ) : error ? (
        <p className="text-sm text-destructive">
          Failed to load snapshots: {error instanceof Error ? error.message : "Unknown error"}
        </p>
      ) : !snapshots?.length ? (
        <Card>
          <CardContent className="p-6 text-sm text-muted-foreground">
            No snapshots yet.
          </CardContent>
        </Card>
      ) : (
        <div className="space-y-3">
          {snapshots.map((snapshot) => (
            <Card key={snapshot.id}>
              <CardContent className="flex flex-wrap items-center justify-between gap-4 p-4">
                <div className="space-y-1">
                  <div className="flex items-center gap-2">
                    <span className="font-medium">{snapshot.site_name}</span>
                    <Badge variant="muted">{snapshot.files} files</Badge>
                    <Badge variant="muted">{formatBytes(snapshot.size_bytes)}</Badge>
                  </div>
                  <p className="text-xs text-muted-foreground">{snapshot.created_at}</p>
                  <p className="break-all font-mono text-xs text-muted-foreground">
                    {snapshot.path}
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <Button
                    size="sm"
                    variant={confirmId === snapshot.id ? "destructive" : "outline"}
                    onClick={() => handleRestore(snapshot.id)}
                    disabled={restore.isPending}
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                    {confirmId === snapshot.id ? "Confirm restore" : "Restore"}
                  </Button>
                  <Button
                    variant={confirmDelete === snapshot.id ? "destructive" : "ghost"}
                    size={confirmDelete === snapshot.id ? "sm" : "icon"}
                    aria-label={
                      confirmDelete === snapshot.id
                        ? `Confirm delete snapshot of ${snapshot.site_name}`
                        : `Delete snapshot of ${snapshot.site_name}`
                    }
                    onClick={() => handleDelete(snapshot.id)}
                    disabled={remove.isPending}
                  >
                    <Trash2 className="h-4 w-4" />
                    {confirmDelete === snapshot.id ? "Confirm delete" : null}
                  </Button>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
