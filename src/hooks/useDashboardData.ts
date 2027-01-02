import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import type {
  AppSettings,
  CreateSiteInput,
  EnvVariable,
  HttpRequestInput,
  OrmKind,
  RuntimeKind,
  ThemePreference,
} from "@/bindings";
import { ipc } from "@/lib/ipc";

export function useAppInfo() {
  return useQuery({
    queryKey: ["appInfo"],
    queryFn: () => ipc.getAppInfo(),
    staleTime: 60_000,
  });
}

export function useSystemHealth() {
  return useQuery({
    queryKey: ["systemHealth"],
    queryFn: () => ipc.getSystemHealth(),
    refetchInterval: 4_000,
  });
}

export function useServices() {
  return useQuery({
    queryKey: ["services"],
    queryFn: () => ipc.listServices(),
    refetchInterval: 3_000,
  });
}

export function useServiceActions() {
  const queryClient = useQueryClient();

  const toggleAutoStart = useMutation({
    mutationFn: ({
      serviceId,
      autoStart,
    }: {
      serviceId: string;
      autoStart: boolean;
    }) => ipc.setServiceAutoStart(serviceId, autoStart),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["services"] });
    },
  });

  const startService = useMutation({
    mutationFn: (serviceId: string) => ipc.startService(serviceId),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["services"] });
      void queryClient.invalidateQueries({ queryKey: ["systemHealth"] });
      void queryClient.invalidateQueries({ queryKey: ["logs"] });
    },
  });

  const stopService = useMutation({
    mutationFn: (serviceId: string) => ipc.stopSupervisedService(serviceId),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["services"] });
      void queryClient.invalidateQueries({ queryKey: ["systemHealth"] });
      void queryClient.invalidateQueries({ queryKey: ["logs"] });
    },
  });

  return { toggleAutoStart, startService, stopService };
}

export function useSites() {
  return useQuery({
    queryKey: ["sites"],
    queryFn: () => ipc.listSites(),
  });
}

export function useSiteActions() {
  const queryClient = useQueryClient();

  const createSite = useMutation({
    mutationFn: (input: CreateSiteInput) => ipc.createSite(input),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sites"] });
    },
  });

  const deleteSite = useMutation({
    mutationFn: (siteId: string) => ipc.deleteSite(siteId),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sites"] });
    },
  });

  const cloneRepo = useMutation({
    mutationFn: ({ url, name }: { url: string; name: string }) =>
      ipc.cloneSiteRepo(url, name),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sites"] });
    },
  });

  return { createSite, deleteSite, cloneRepo };
}

export function useSiteSnapshots() {
  return useQuery({
    queryKey: ["siteSnapshots"],
    queryFn: () => ipc.listSiteSnapshots(),
  });
}

export function useSnapshotActions() {
  const queryClient = useQueryClient();
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["siteSnapshots"] });
  };

  const create = useMutation({
    mutationFn: (siteId: string) => ipc.createSiteSnapshot(siteId),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: (id: string) => ipc.deleteSiteSnapshot(id),
    onSuccess: refresh,
  });
  const restore = useMutation({
    mutationFn: (id: string) => ipc.restoreSiteSnapshot(id),
  });

  return { create, remove, restore };
}

export function useWebhookStatus() {
  return useQuery({
    queryKey: ["webhookStatus"],
    queryFn: () => ipc.getWebhookStatus(),
    refetchInterval: 3_000,
  });
}

export function useWebhookRequests() {
  return useQuery({
    queryKey: ["webhookRequests"],
    queryFn: () => ipc.listWebhookRequests(50),
    refetchInterval: 2_000,
  });
}

export function useWebhookActions() {
  const queryClient = useQueryClient();
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["webhookStatus"] });
    void queryClient.invalidateQueries({ queryKey: ["webhookRequests"] });
  };

  const start = useMutation({
    mutationFn: (port: number) => ipc.startWebhookListener(port),
    onSuccess: refresh,
  });
  const stop = useMutation({
    mutationFn: () => ipc.stopWebhookListener(),
    onSuccess: refresh,
  });
  const clear = useMutation({
    mutationFn: () => ipc.clearWebhookRequests(),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: (id: string) => ipc.deleteWebhookRequest(id),
    onSuccess: refresh,
  });

  return { start, stop, clear, remove };
}

export function useSiteEnv(siteId: string | null) {
  return useQuery({
    queryKey: ["siteEnv", siteId],
    queryFn: () => ipc.readSiteEnv(siteId ?? ""),
    enabled: Boolean(siteId),
  });
}

export function useSaveSiteEnv() {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: ({ siteId, variables }: { siteId: string; variables: EnvVariable[] }) =>
      ipc.saveSiteEnv(siteId, variables),
    onSuccess: (_data, variables) => {
      void queryClient.invalidateQueries({ queryKey: ["siteEnv", variables.siteId] });
    },
  });
}

export function useSiteOrms() {
  return useQuery({
    queryKey: ["siteOrms"],
    queryFn: () => ipc.listSiteOrms(),
  });
}

export function useRunOrmAction() {
  return useMutation({
    mutationFn: ({
      siteId,
      kind,
      action,
    }: {
      siteId: string;
      kind: OrmKind;
      action: string;
    }) => ipc.runOrmAction(siteId, kind, action),
  });
}

export function useGlobalOrms() {
  return useQuery({
    queryKey: ["globalOrms"],
    queryFn: () => ipc.listGlobalOrms(),
  });
}

export function useGlobalOrmActions() {
  const queryClient = useQueryClient();
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["globalOrms"] });
    void queryClient.invalidateQueries({ queryKey: ["siteOrms"] });
  };
  const install = useMutation({
    mutationFn: (kind: OrmKind) => ipc.installGlobalOrm(kind),
    onSuccess: refresh,
  });
  const uninstall = useMutation({
    mutationFn: (kind: OrmKind) => ipc.uninstallGlobalOrm(kind),
    onSuccess: refresh,
  });
  return { install, uninstall };
}

export function useRecentLogs(serviceId: string | null) {
  return useQuery({
    queryKey: ["logs", serviceId],
    queryFn: () => ipc.getRecentLogs(serviceId, 200),
    refetchInterval: 2_000,
  });
}

export function useDatabaseConnections() {
  return useQuery({
    queryKey: ["dbConnections"],
    queryFn: () => ipc.listDatabaseConnections(),
  });
}

export function useInstalledRuntimes() {
  return useQuery({
    queryKey: ["runtimes"],
    queryFn: () => ipc.listInstalledRuntimes(),
  });
}

export function useAvailableRuntimes() {
  return useQuery({
    queryKey: ["availableRuntimes"],
    queryFn: () => ipc.getAvailableRuntimes(),
    staleTime: Infinity,
  });
}

export function useRuntimeActions() {
  const queryClient = useQueryClient();

  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: ["runtimes"] });
    void queryClient.invalidateQueries({ queryKey: ["services"] });
  };

  const installRuntime = useMutation({
    mutationFn: ({
      kind,
      version,
    }: {
      kind: RuntimeKind;
      version: string;
    }) => ipc.installRuntime(kind, version),
    onSuccess: invalidate,
  });

  const uninstallRuntime = useMutation({
    mutationFn: (runtimeId: string) => ipc.uninstallRuntime(runtimeId),
    onSuccess: invalidate,
  });

  const setDefaultRuntime = useMutation({
    mutationFn: (runtimeId: string) => ipc.setDefaultRuntime(runtimeId),
    onSuccess: invalidate,
  });

  return { installRuntime, uninstallRuntime, setDefaultRuntime };
}

export function useListeningPorts() {
  return useQuery({
    queryKey: ["ports"],
    queryFn: () => ipc.listListeningPorts(),
    refetchInterval: 3_000,
  });
}

export function usePortActions() {
  const queryClient = useQueryClient();

  const killProcess = useMutation({
    mutationFn: (pid: number) => ipc.killPortProcess(pid),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["ports"] });
    },
  });

  return { killProcess };
}

export function useProxyRoutes() {
  return useQuery({
    queryKey: ["proxyRoutes"],
    queryFn: () => ipc.listProxyRoutes(),
  });
}

export function useProxyActions() {
  const queryClient = useQueryClient();
  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: ["proxyRoutes"] });
    void queryClient.invalidateQueries({ queryKey: ["systemHealth"] });
  };

  const saveRoute = useMutation({
    mutationFn: ({ domain, upstream }: { domain: string; upstream: string }) =>
      ipc.saveProxyRoute(domain, upstream),
    onSuccess: invalidate,
  });

  const deleteRoute = useMutation({
    mutationFn: (routeId: string) => ipc.deleteProxyRoute(routeId),
    onSuccess: invalidate,
  });

  return { saveRoute, deleteRoute };
}

export function useHttpRequest() {
  return useMutation({
    mutationFn: (input: HttpRequestInput) => ipc.sendHttpRequest(input),
  });
}

export function useConfigDoctor() {
  return useMutation({
    mutationFn: () => ipc.runConfigDoctor(),
  });
}

export function useProfileActions() {
  const queryClient = useQueryClient();

  const exportProfile = useMutation({
    mutationFn: (directory: string) => ipc.exportProfile(directory),
  });

  const importProfile = useMutation({
    mutationFn: (path: string) => ipc.importProfile(path),
    onSuccess: () => {
      for (const key of ["sites", "proxyRoutes", "runtimes", "settings"]) {
        void queryClient.invalidateQueries({ queryKey: [key] });
      }
    },
  });

  return { exportProfile, importProfile };
}

export function useSettings() {
  return useQuery({
    queryKey: ["settings"],
    queryFn: () => ipc.getSettings(),
  });
}

export function useSettingsActions() {
  const queryClient = useQueryClient();

  const updateTheme = useMutation({
    mutationFn: (theme: ThemePreference) => ipc.setTheme(theme),
    onSuccess: (updated) => {
      queryClient.setQueryData(["settings"], updated);
    },
  });

  const saveSettings = useMutation({
    mutationFn: (settings: AppSettings) => ipc.saveSettings(settings),
    onSuccess: (updated) => {
      queryClient.setQueryData(["settings"], updated);
    },
  });

  return { updateTheme, saveSettings };
}
