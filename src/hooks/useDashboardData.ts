import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import type { CreateSiteInput, RuntimeKind, ThemePreference, AppSettings } from "@/bindings";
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

  const startProbe = useMutation({
    mutationFn: (serviceId: string) => ipc.startSupervisorProbe(serviceId),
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

  return { toggleAutoStart, startProbe, stopService };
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

  return { createSite, deleteSite };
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
