import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { Layout } from "@/components/Layout";
import { AppStorePage } from "@/pages/AppStorePage";
import { DatabasesPage } from "@/pages/DatabasesPage";
import { EnvPage } from "@/pages/EnvPage";
import { HttpClientPage } from "@/pages/HttpClientPage";
import { LogsPage } from "@/pages/LogsPage";
import { MailPage } from "@/pages/MailPage";
import { OrmToolsPage } from "@/pages/OrmToolsPage";
import { OverviewPage } from "@/pages/OverviewPage";
import { PortsPage } from "@/pages/PortsPage";
import { ProxyPage } from "@/pages/ProxyPage";
import { ServicesPage } from "@/pages/ServicesPage";
import { SitesPage } from "@/pages/SitesPage";
import { SnapshotsPage } from "@/pages/SnapshotsPage";
import { SystemPage } from "@/pages/SystemPage";
import { WebhooksPage } from "@/pages/WebhooksPage";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      refetchOnWindowFocus: false,
    },
  },
});

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <BrowserRouter>
        <Routes>
          <Route element={<Layout />}>
            <Route index element={<OverviewPage />} />
            <Route path="services" element={<ServicesPage />} />
            <Route path="sites" element={<SitesPage />} />
            <Route path="env" element={<EnvPage />} />
            <Route path="snapshots" element={<SnapshotsPage />} />
            <Route path="proxy" element={<ProxyPage />} />
            <Route path="ports" element={<PortsPage />} />
            <Route path="databases" element={<DatabasesPage />} />
            <Route path="orms" element={<OrmToolsPage />} />
            <Route path="mail" element={<MailPage />} />
            <Route path="logs" element={<LogsPage />} />
            <Route path="http" element={<HttpClientPage />} />
            <Route path="dev-tools" element={<AppStorePage devToolsOnly />} />
            <Route path="app-store" element={<AppStorePage />} />
            <Route path="webhooks" element={<WebhooksPage />} />
            <Route path="system" element={<SystemPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Route>
        </Routes>
      </BrowserRouter>
    </QueryClientProvider>
  );
}

export default App;
