import {
  commands,
  events,
  type AppInfo,
  type AppSettings,
  type CreateSiteInput,
  type DbConnectionInfo,
  type Diagnostic,
  type EnvVariable,
  type GlobalOrmCli,
  type HttpRequestInput,
  type HttpResponseOutput,
  type InstalledRuntime,
  type IpcError,
  type ListeningPort,
  type LogEntry,
  type ManifestArtifact,
  type OrmCommandOutput,
  type OrmKind,
  type ProfileImportSummary,
  type ProxyRoute,
  type Result,
  type RuntimeKind,
  type ServiceRecord,
  type SiteEnvFile,
  type SiteOrm,
  type SiteRecord,
  type SiteSnapshot,
  type SnapshotSummary,
  type SystemHealth,
  type ThemePreference,
  type WebhookRequest,
  type WebhookStatus,
} from "@/bindings";

export class IpcClientError extends Error {
  readonly code: string;

  constructor(err: IpcError) {
    super(err.message);
    this.name = "IpcClientError";
    this.code = err.code;
  }
}

function unwrap<T>(res: Result<T, IpcError>): T {
  if (res.status === "ok") {
    return res.data;
  }
  throw new IpcClientError(res.error);
}

export const ipc = {
  async getAppInfo(): Promise<AppInfo> {
    return unwrap(await commands.getAppInfo());
  },

  async getSystemHealth(): Promise<SystemHealth> {
    return unwrap(await commands.getSystemHealth());
  },

  async listServices(): Promise<ServiceRecord[]> {
    return unwrap(await commands.listServices());
  },

  async setServiceAutoStart(
    serviceId: string,
    autoStart: boolean
  ): Promise<void> {
    unwrap(await commands.setServiceAutoStart(serviceId, autoStart));
  },

  async startService(serviceId: string): Promise<number> {
    return unwrap(await commands.startService(serviceId));
  },

  async stopSupervisedService(serviceId: string): Promise<void> {
    unwrap(await commands.stopSupervisedService(serviceId));
  },

  async getRecentLogs(
    serviceId: string | null,
    limit: number
  ): Promise<LogEntry[]> {
    return unwrap(await commands.getRecentLogs(serviceId, limit));
  },

  async listSites(): Promise<SiteRecord[]> {
    return unwrap(await commands.listSites());
  },

  async createSite(input: CreateSiteInput): Promise<SiteRecord> {
    return unwrap(await commands.createSite(input));
  },

  async deleteSite(siteId: string): Promise<void> {
    unwrap(await commands.deleteSite(siteId));
  },

  async previewCaddyfile(): Promise<string> {
    return unwrap(await commands.previewCaddyfile());
  },

  async listInstalledRuntimes(): Promise<InstalledRuntime[]> {
    return unwrap(await commands.listInstalledRuntimes());
  },

  async getAvailableRuntimes(): Promise<ManifestArtifact[]> {
    return unwrap(await commands.getAvailableRuntimes());
  },

  async installRuntime(kind: RuntimeKind, version: string): Promise<InstalledRuntime> {
    return unwrap(await commands.installRuntime(kind, version));
  },

  async uninstallRuntime(runtimeId: string): Promise<void> {
    unwrap(await commands.uninstallRuntime(runtimeId));
  },

  async setDefaultRuntime(runtimeId: string): Promise<void> {
    unwrap(await commands.setDefaultRuntime(runtimeId));
  },

  async listDatabaseConnections(): Promise<DbConnectionInfo[]> {
    return unwrap(await commands.listDatabaseConnections());
  },

  async listListeningPorts(): Promise<ListeningPort[]> {
    return unwrap(await commands.listListeningPorts());
  },

  async killPortProcess(pid: number): Promise<void> {
    unwrap(await commands.killPortProcess(pid));
  },

  async listProxyRoutes(): Promise<ProxyRoute[]> {
    return unwrap(await commands.listProxyRoutes());
  },

  async saveProxyRoute(domain: string, upstream: string): Promise<ProxyRoute> {
    return unwrap(await commands.saveProxyRoute(domain, upstream));
  },

  async deleteProxyRoute(routeId: string): Promise<void> {
    unwrap(await commands.deleteProxyRoute(routeId));
  },

  async sendHttpRequest(input: HttpRequestInput): Promise<HttpResponseOutput> {
    return unwrap(await commands.sendHttpRequest(input));
  },

  async runConfigDoctor(): Promise<Diagnostic[]> {
    return unwrap(await commands.runConfigDoctor());
  },

  async createSiteSnapshot(siteId: string): Promise<SiteSnapshot> {
    return unwrap(await commands.createSiteSnapshot(siteId));
  },

  async listSiteSnapshots(): Promise<SiteSnapshot[]> {
    return unwrap(await commands.listSiteSnapshots());
  },

  async deleteSiteSnapshot(id: string): Promise<void> {
    unwrap(await commands.deleteSiteSnapshot(id));
  },

  async restoreSiteSnapshot(id: string): Promise<SnapshotSummary> {
    return unwrap(await commands.restoreSiteSnapshot(id));
  },

  async startWebhookListener(port: number): Promise<WebhookStatus> {
    return unwrap(await commands.startWebhookListener(port));
  },

  async stopWebhookListener(): Promise<WebhookStatus> {
    return unwrap(await commands.stopWebhookListener());
  },

  async getWebhookStatus(): Promise<WebhookStatus> {
    return unwrap(await commands.getWebhookStatus());
  },

  async listWebhookRequests(limit: number): Promise<WebhookRequest[]> {
    return unwrap(await commands.listWebhookRequests(limit));
  },

  async deleteWebhookRequest(id: string): Promise<void> {
    unwrap(await commands.deleteWebhookRequest(id));
  },

  async clearWebhookRequests(): Promise<void> {
    unwrap(await commands.clearWebhookRequests());
  },

  async readSiteEnv(siteId: string): Promise<SiteEnvFile> {
    return unwrap(await commands.readSiteEnv(siteId));
  },

  async saveSiteEnv(siteId: string, variables: EnvVariable[]): Promise<SiteEnvFile> {
    return unwrap(await commands.saveSiteEnv(siteId, variables));
  },

  async listSiteOrms(): Promise<SiteOrm[]> {
    return unwrap(await commands.listSiteOrms());
  },

  async runOrmAction(
    siteId: string,
    kind: OrmKind,
    action: string
  ): Promise<OrmCommandOutput> {
    return unwrap(await commands.runOrmAction(siteId, kind, action));
  },

  async listGlobalOrms(): Promise<GlobalOrmCli[]> {
    return unwrap(await commands.listGlobalOrms());
  },

  async installGlobalOrm(kind: OrmKind): Promise<OrmCommandOutput> {
    return unwrap(await commands.installGlobalOrm(kind));
  },

  async uninstallGlobalOrm(kind: OrmKind): Promise<OrmCommandOutput> {
    return unwrap(await commands.uninstallGlobalOrm(kind));
  },

  async exportProfile(directory: string): Promise<string> {
    return unwrap(await commands.exportProfile(directory));
  },

  async importProfile(path: string): Promise<ProfileImportSummary> {
    return unwrap(await commands.importProfile(path));
  },

  async cloneSiteRepo(url: string, name: string): Promise<SiteRecord> {
    return unwrap(await commands.cloneSiteRepo(url, name));
  },

  async getSettings(): Promise<AppSettings> {
    return unwrap(await commands.getSettings());
  },

  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    return unwrap(await commands.saveSettings(settings));
  },

  async setTheme(theme: ThemePreference): Promise<AppSettings> {
    return unwrap(await commands.setTheme(theme));
  },

  onServiceStatusChanged(
    handler: (payload: {
      service_id: string;
      status: ServiceRecord["status"];
      pid: number | null;
    }) => void
  ) {
    return events.serviceStatusChangedEvent.listen((event) =>
      handler(event.payload)
    );
  },

  onProcessLog(handler: (entry: LogEntry) => void) {
    return events.processLogEvent.listen((event) => handler(event.payload.entry));
  },

  onSystemMetrics(handler: (health: SystemHealth) => void) {
    return events.systemMetricsEvent.listen((event) =>
      handler(event.payload.health)
    );
  },

  onRuntimeInstallProgress(
    handler: (payload: {
      artifact_id: string;
      downloaded_bytes: number;
      total_bytes: number;
    }) => void
  ) {
    return events.runtimeInstallProgressEvent.listen((event) =>
      handler(event.payload)
    );
  },
};
