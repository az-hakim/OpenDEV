import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { Layout } from "@/components/Layout";
import { AppStorePage } from "@/pages/AppStorePage";
import { DatabasesPage } from "@/pages/DatabasesPage";
import { LogsPage } from "@/pages/LogsPage";
import { MailPage } from "@/pages/MailPage";
import { OverviewPage } from "@/pages/OverviewPage";
import { ServicesPage } from "@/pages/ServicesPage";
import { SitesPage } from "@/pages/SitesPage";
import { SystemPage } from "@/pages/SystemPage";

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
            <Route path="databases" element={<DatabasesPage />} />
            <Route path="mail" element={<MailPage />} />
            <Route path="logs" element={<LogsPage />} />
            <Route path="app-store" element={<AppStorePage />} />
            <Route path="system" element={<SystemPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Route>
        </Routes>
      </BrowserRouter>
    </QueryClientProvider>
  );
}

export default App;
