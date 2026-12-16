import { Mail } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";

export function MailPage() {
  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Mail</h1>
          <p className="text-sm text-muted-foreground">
            Local SMTP catcher inbox bound to <span className="font-mono">127.0.0.1:1025</span>.
          </p>
        </div>
        <Badge variant="muted">Not packaged yet</Badge>
      </div>

      <Card>
        <CardContent className="flex flex-col items-center justify-center p-12 text-center">
          <Mail className="mb-3 h-9 w-9 text-muted-foreground" />
          <div className="text-sm font-medium">No captured messages</div>
          <p className="mt-1 max-w-md text-xs text-muted-foreground">
            Mailpit is not in the App Store manifest yet. Once a verified Mailpit build is added,
            it will run supervised on 127.0.0.1:1025 and captured messages will appear here.
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
