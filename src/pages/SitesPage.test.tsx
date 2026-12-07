import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SitesPage } from "./SitesPage";

const { cloneSiteRepo } = vi.hoisted(() => ({
  cloneSiteRepo: vi.fn().mockResolvedValue({}),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    listSites: vi.fn().mockResolvedValue([]),
    cloneSiteRepo,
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
});
