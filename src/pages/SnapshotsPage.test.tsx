import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SnapshotsPage } from "./SnapshotsPage";

const {
  listSites,
  listSiteSnapshots,
  createSiteSnapshot,
  deleteSiteSnapshot,
  restoreSiteSnapshot,
} = vi.hoisted(
  () => ({
    listSites: vi.fn().mockResolvedValue([{ id: "s1", name: "Shop", domain: "shop.test" }]),
    listSiteSnapshots: vi.fn().mockResolvedValue([
      {
        id: "snap-1",
        site_id: "s1",
        site_name: "Shop",
        path: "/data/backups/snapshots/shop.zip",
        files: 12,
        size_bytes: 2048,
        created_at: "2026-12-16T00:00:00Z",
      },
    ]),
    createSiteSnapshot: vi.fn().mockResolvedValue({}),
    deleteSiteSnapshot: vi.fn().mockResolvedValue(undefined),
    restoreSiteSnapshot: vi.fn().mockResolvedValue({ files: 12, bytes: 2048 }),
  })
);

vi.mock("@/lib/ipc", () => ({
  ipc: {
    listSites,
    listSiteSnapshots,
    createSiteSnapshot,
    deleteSiteSnapshot,
    restoreSiteSnapshot,
  },
}));

describe("SnapshotsPage", () => {
  it("takes a snapshot and requires confirmation before restoring", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <SnapshotsPage />
      </QueryClientProvider>
    );

    expect(await screen.findByText("/data/backups/snapshots/shop.zip")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Snapshot$/ }));
    await waitFor(() => expect(createSiteSnapshot).toHaveBeenCalledWith("s1"));

    fireEvent.click(screen.getByRole("button", { name: "Restore" }));
    expect(restoreSiteSnapshot).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm restore" }));
    await waitFor(() => expect(restoreSiteSnapshot).toHaveBeenCalledWith("snap-1"));
  });

  it("requires confirmation before deleting a snapshot", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <SnapshotsPage />
      </QueryClientProvider>
    );

    expect(await screen.findByText("/data/backups/snapshots/shop.zip")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete snapshot of Shop" }));
    expect(deleteSiteSnapshot).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete snapshot of Shop" }));
    await waitFor(() => expect(deleteSiteSnapshot).toHaveBeenCalledWith("snap-1"));
  });
});
