import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SitesPage } from "./SitesPage";

const { listSites, cloneSiteRepo, createSite, deleteSite } = vi.hoisted(() => ({
  listSites: vi.fn().mockResolvedValue([]),
  cloneSiteRepo: vi.fn().mockResolvedValue({}),
  createSite: vi.fn().mockResolvedValue({}),
  deleteSite: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    listSites,
    cloneSiteRepo,
    createSite,
    deleteSite,
  },
}));

describe("SitesPage", () => {
  it("clones a repository into a new site", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <SitesPage />
      </QueryClientProvider>
    );

    await screen.findByText("No sites configured yet");
    fireEvent.change(screen.getByLabelText("Repository URL"), {
      target: { value: "  https://github.com/acme/store.git " },
    });
    fireEvent.change(screen.getByLabelText("Project name"), {
      target: { value: "Store" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Clone" }));

    await waitFor(() =>
      expect(cloneSiteRepo).toHaveBeenCalledWith("https://github.com/acme/store.git", "Store")
    );
  });

  it("requires a second click before deleting a site", async () => {
    listSites.mockResolvedValueOnce([
      {
        id: "site-1",
        name: "Shop",
        domain: "shop.test",
        path: "/srv/shop",
        document_root: "public",
        php_version: null,
        node_version: null,
        https_enabled: true,
        xdebug_enabled: false,
        created_at: "2026-12-17T00:00:00Z",
      },
    ]);
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <SitesPage />
      </QueryClientProvider>
    );

    expect(await screen.findByText("https://shop.test:8443")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete Shop" }));
    expect(deleteSite).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete Shop" }));
    await waitFor(() => expect(deleteSite).toHaveBeenCalledWith("site-1"));
  });
});
