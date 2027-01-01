import { useEffect, useRef } from "react";
import { NavLink, Outlet } from "react-router-dom";
import {
  Activity,
  Archive,
  Database,
  FileText,
  Globe,
  HardDrive,
  Layers,
  LayoutDashboard,
  Mail,
  Moon,
  Network,
  Package,
  ScrollText,
  Search,
  Send,
  Server,
  Settings,
  Sun,
  Waypoints,
  Webhook,
  Wrench,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useAppInfo, useSettings, useSettingsActions, useSystemHealth } from "@/hooks/useDashboardData";
import { cn } from "@/lib/utils";
import { useUiStore } from "@/store/uiStore";

const NAV_ITEMS = [
  { to: "/", label: "Overview", icon: LayoutDashboard },
  { to: "/services", label: "Services", icon: Server },
  { to: "/sites", label: "Sites", icon: Globe },
  { to: "/env", label: "Environment", icon: FileText },
  { to: "/snapshots", label: "Snapshots", icon: Archive },
  { to: "/proxy", label: "Proxy", icon: Waypoints },
  { to: "/ports", label: "Ports", icon: Network },
  { to: "/databases", label: "Databases", icon: Database },
  { to: "/orms", label: "ORMs", icon: Layers },
  { to: "/mail", label: "Mail", icon: Mail },
  { to: "/logs", label: "Logs", icon: ScrollText },
  { to: "/http", label: "HTTP", icon: Send },
  { to: "/webhooks", label: "Webhooks", icon: Webhook },
  { to: "/dev-tools", label: "Dev Tools", icon: Wrench },
  { to: "/app-store", label: "App Store", icon: Package },
  { to: "/system", label: "System", icon: Settings },
];

export function Layout() {
  const searchInputRef = useRef<HTMLInputElement>(null);
  const { searchQuery, setSearchQuery, theme, setTheme } = useUiStore();
  const { data: appInfo } = useAppInfo();
  const { data: health } = useSystemHealth();
  const { data: settings } = useSettings();
  const { updateTheme } = useSettingsActions();

  useEffect(() => {
    if (settings?.theme) {
      setTheme(settings.theme);
    }
  }, [settings?.theme, setTheme]);

  useEffect(() => {
    const root = document.documentElement;
    if (theme === "light") {
      root.classList.remove("dark");
    } else if (theme === "dark") {
      root.classList.add("dark");
    } else {
      const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      root.classList.toggle("dark", prefersDark);
    }
  }, [theme]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const toggleTheme = () => {
    const next = theme === "dark" ? "light" : "dark";
    setTheme(next);
    updateTheme.mutate(next);
  };

  const healthScore = health?.health_score ?? 100;
  const healthVariant =
    healthScore >= 80 ? "success" : healthScore >= 50 ? "warning" : "danger";

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground">
      <aside
        aria-label="Primary navigation"
        className="flex w-60 shrink-0 flex-col border-r bg-card/60"
      >
        <div className="flex h-14 items-center gap-2.5 border-b px-4">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-primary text-primary-foreground shadow-sm">
            <HardDrive className="h-4 w-4" />
          </div>
          <div className="min-w-0">
            <div className="truncate text-sm font-semibold tracking-tight">
              {appInfo?.name ?? "OpenDEV"}
            </div>
            <div className="text-[11px] text-muted-foreground">
              v{appInfo?.version ?? "0.1.0"}
            </div>
          </div>
        </div>

        <nav className="flex-1 space-y-1 overflow-y-auto p-3">
          {NAV_ITEMS.map(({ to, label, icon: Icon }) => (
            <NavLink
              key={to}
              to={to}
              end={to === "/"}
              className={({ isActive }) =>
                cn(
                  "flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  isActive
                    ? "bg-primary/15 text-primary"
                    : "text-muted-foreground hover:bg-accent hover:text-foreground"
                )
              }
            >
              <Icon className="h-4 w-4 shrink-0" />
              <span>{label}</span>
            </NavLink>
          ))}
        </nav>

        <div className="border-t p-3 text-xs text-muted-foreground">
          <div className="flex items-center justify-between">
            <span>Host</span>
            <span className="font-mono uppercase">{appInfo?.os ?? "detecting"}</span>
          </div>
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center justify-between gap-4 border-b bg-card/40 px-6">
          <div className="relative flex w-full max-w-md items-center">
            <Search className="pointer-events-none absolute left-3 h-4 w-4 text-muted-foreground" />
            <input
              ref={searchInputRef}
              type="search"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search services, sites, logs... (Ctrl+K)"
              aria-label="Global search"
              className="h-9 w-full rounded-md border border-input bg-background pl-9 pr-3 text-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
          </div>

          <div className="flex items-center gap-3">
            <Badge variant={healthVariant} aria-label="System health">
              <Activity className="h-3.5 w-3.5" />
              <span>Health {healthScore}%</span>
            </Badge>

            <Button
              variant="ghost"
              size="icon"
              onClick={toggleTheme}
              aria-label="Toggle color theme"
              title="Toggle theme"
            >
              {theme === "dark" ? (
                <Sun className="h-4 w-4" />
              ) : (
                <Moon className="h-4 w-4" />
              )}
            </Button>
          </div>
        </header>

        <main className="flex-1 overflow-y-auto p-6">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
