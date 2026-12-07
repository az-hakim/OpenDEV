import { useState, type FormEvent } from "react";
import { Play, Send } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useHttpRequest } from "@/hooks/useDashboardData";
import { parseHeaderLines } from "@/lib/httpHeaders";

const METHODS = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

export function HttpClientPage() {
  const send = useHttpRequest();
  const [method, setMethod] = useState("GET");
  const [url, setUrl] = useState("http://127.0.0.1:8080/");
  const [headers, setHeaders] = useState("");
  const [body, setBody] = useState("");

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    const hasBody = !["GET", "HEAD"].includes(method) && body.length > 0;
    send.mutate({
      method,
      url: url.trim(),
      headers: parseHeaderLines(headers),
      body: hasBody ? body : null,
    });
  };

  const response = send.data;
  const statusVariant =
    response === undefined ? "muted" : response.status < 400 ? "success" : response.status < 500 ? "warning" : "danger";

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">HTTP Client</h1>
        <p className="text-sm text-muted-foreground">
          Send requests to your local sites or any API without leaving OpenDEV.
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Request</CardTitle>
        </CardHeader>
        <CardContent>
          <form onSubmit={handleSubmit} className="space-y-3">
            <div className="flex flex-wrap gap-2">
              <select
                value={method}
                onChange={(e) => setMethod(e.target.value)}
                aria-label="HTTP method"
                className="h-9 rounded-md border border-input bg-background px-2 text-sm"
              >
                {METHODS.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
              <input
                type="url"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                placeholder="http://myapp.test/api/health"
                aria-label="Request URL"
                className="h-9 min-w-0 flex-1 rounded-md border border-input bg-background px-3 text-sm"
                required
              />
              <Button type="submit" size="sm" disabled={send.isPending}>
                <Send className="h-4 w-4" />
                Send
              </Button>
            </div>

            <div className="grid gap-3 md:grid-cols-2">
              <label className="text-xs text-muted-foreground">
                Headers (one <span className="font-mono">Name: value</span> per line)
                <textarea
                  value={headers}
                  onChange={(e) => setHeaders(e.target.value)}
                  rows={4}
                  spellCheck={false}
                  className="mt-1 w-full rounded-md border border-input bg-background p-2 font-mono text-xs"
                />
              </label>
              <label className="text-xs text-muted-foreground">
                Body
                <textarea
                  value={body}
                  onChange={(e) => setBody(e.target.value)}
                  rows={4}
                  spellCheck={false}
                  placeholder='{ "hello": "world" }'
                  className="mt-1 w-full rounded-md border border-input bg-background p-2 font-mono text-xs"
                />
              </label>
            </div>
          </form>

          {send.isError ? (
            <p className="mt-3 text-sm text-destructive">
              {send.error instanceof Error ? send.error.message : "Request failed"}
            </p>
          ) : null}
        </CardContent>
      </Card>

      {response ? (
        <Card>
          <CardHeader>
            <CardTitle className="flex flex-wrap items-center gap-3">
              Response
              <Badge variant={statusVariant} className="font-mono">
                {response.status}
              </Badge>
              <span className="text-xs font-normal text-muted-foreground">
                {response.duration_ms} ms
              </span>
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            <div className="rounded-md bg-secondary p-2 font-mono text-[11px]">
              {response.headers.map((header) => (
                <div key={header.name} className="break-all">
                  <span className="text-muted-foreground">{header.name}:</span> {header.value}
                </div>
              ))}
            </div>
            <pre className="max-h-96 overflow-auto whitespace-pre-wrap break-all rounded-md border bg-background p-3 text-xs">
              {response.body || "(empty body)"}
            </pre>
          </CardContent>
        </Card>
      ) : send.isPending ? (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <Play className="h-3.5 w-3.5" /> Waiting for the response...
        </p>
      ) : null}
    </div>
  );
}
