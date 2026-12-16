import { useState } from "react";
import { Play, Square, Trash2, Webhook } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  useWebhookActions,
  useWebhookRequests,
  useWebhookStatus,
} from "@/hooks/useDashboardData";

export function WebhooksPage() {
  const { data: status } = useWebhookStatus();
  const { data: requests, isLoading } = useWebhookRequests();
  const { start, stop, clear, remove } = useWebhookActions();

  const [port, setPort] = useState("4040");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);

  const selected = requests?.find((request) => request.id === selectedId) ?? null;
  const error = start.error ?? stop.error ?? clear.error ?? remove.error;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Webhooks</h1>
        <p className="text-sm text-muted-foreground">
          Point a webhook at <span className="font-mono">127.0.0.1</span> and inspect what
          arrives. The newest 200 requests are kept; bodies are capped at 1 MB.
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Webhook className="h-4 w-4" />
            Capture endpoint
          </CardTitle>
          <CardDescription>
            {status?.listening ? (
              <span className="font-mono">{status.url}</span>
            ) : (
              "The listener is stopped."
            )}
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-wrap items-end gap-2">
          <label className="flex flex-col gap-1 text-xs text-muted-foreground">
            Port
            <input
              type="number"
              min={1024}
              max={65535}
              value={port}
              onChange={(e) => setPort(e.target.value)}
              aria-label="Port"
              disabled={status?.listening}
              className="h-9 w-28 rounded-md border border-input bg-background px-3 font-mono text-sm disabled:opacity-60"
            />
          </label>
          {status?.listening ? (
            <Button size="sm" variant="outline" onClick={() => stop.mutate()} disabled={stop.isPending}>
              <Square className="h-3.5 w-3.5" />
              Stop
            </Button>
          ) : (
            <Button
              size="sm"
              onClick={() => start.mutate(Number(port))}
              disabled={start.isPending}
            >
              <Play className="h-3.5 w-3.5" />
              Start
            </Button>
          )}
          <Badge variant={status?.listening ? "default" : "muted"}>
            {status?.listening ? "Listening" : "Stopped"}
          </Badge>
        </CardContent>
      </Card>

      {error ? (
        <p className="text-sm text-destructive">
          {error instanceof Error ? error.message : "Webhook action failed"}
        </p>
      ) : null}

      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <div>
            <CardTitle>Captured requests</CardTitle>
            <CardDescription>{requests?.length ?? 0} shown</CardDescription>
          </div>
          <Button
            size="sm"
            variant={confirmClear ? "destructive" : "ghost"}
            onClick={() => {
              if (confirmClear) {
                setConfirmClear(false);
                clear.mutate();
              } else {
                setConfirmClear(true);
              }
            }}
            disabled={!requests?.length || clear.isPending}
          >
            <Trash2 className="h-3.5 w-3.5" />
            {confirmClear ? "Confirm clear" : "Clear all"}
          </Button>
        </CardHeader>
        <CardContent>
          {isLoading ? (
            <p className="text-sm text-muted-foreground">Loading captures...</p>
          ) : !requests?.length ? (
            <p className="text-sm text-muted-foreground">
              Nothing captured yet. Send a test request with{" "}
              <span className="font-mono">
                {`curl -X POST ${status?.url || "http://127.0.0.1:4040"}/hook -d '{"ok":true}'`}
              </span>
            </p>
          ) : (
            <div className="grid gap-4 lg:grid-cols-2">
              <div className="space-y-1">
                {requests.map((request) => (
                  <button
                    key={request.id}
                    type="button"
                    onClick={() => setSelectedId(request.id)}
                    className={`flex w-full items-center justify-between gap-2 rounded-md border px-3 py-2 text-left text-sm ${
                      request.id === selectedId ? "border-primary bg-muted" : "border-border"
                    }`}
                  >
                    <span className="flex min-w-0 items-center gap-2">
                      <Badge variant="muted">{request.method}</Badge>
                      <span className="truncate font-mono text-xs">{request.path}</span>
                    </span>
                    <span className="shrink-0 text-xs text-muted-foreground">
                      {request.size} B
                    </span>
                  </button>
                ))}
              </div>

              {selected ? (
                <div className="space-y-2 rounded-md border p-3">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="font-mono text-sm">
                        {selected.method} {selected.path}
                      </div>
                      <div className="text-xs text-muted-foreground">{selected.received_at}</div>
                    </div>
                    <Button
                      variant={confirmRemove === selected.id ? "destructive" : "ghost"}
                      size={confirmRemove === selected.id ? "sm" : "icon"}
                      aria-label={
                        confirmRemove === selected.id
                          ? "Confirm delete capture"
                          : "Delete capture"
                      }
                      onClick={() => {
                        if (confirmRemove === selected.id) {
                          setConfirmRemove(null);
                          remove.mutate(selected.id);
                          setSelectedId(null);
                        } else {
                          setConfirmRemove(selected.id);
                        }
                      }}
                    >
                      <Trash2 className="h-4 w-4" />
                      {confirmRemove === selected.id ? "Confirm" : null}
                    </Button>
                  </div>
                  <div className="space-y-1 text-xs">
                    {selected.headers.map((header, index) => (
                      <div key={index} className="font-mono">
                        <span className="text-muted-foreground">{header.name}:</span>{" "}
                        {header.value}
                      </div>
                    ))}
                  </div>
                  <pre className="max-h-64 overflow-auto rounded bg-muted p-2 text-xs">
                    {selected.body || "(empty body)"}
                  </pre>
                </div>
              ) : null}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
