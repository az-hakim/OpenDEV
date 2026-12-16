import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ProxyPage } from "./ProxyPage";

const { listProxyRoutes, deleteProxyRoute } = vi.hoisted(() => ({
  listProxyRoutes: vi.fn().mockResolvedValue([
    {
      id: "r1",
      domain: "api.test",
      upstream: "http://127.0.0.1:3000",
      created_at: "2026-12-17T00:00:00Z",
    },
  ]),
  deleteProxyRoute: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    listProxyRoutes,
    saveProxyRoute: vi.fn(),
    deleteProxyRoute,
  },
}));

describe("ProxyPage", () => {
  it("requires confirmation before deleting a route", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <ProxyPage />
      </QueryClientProvider>
    );

    expect(await screen.findByText("api.test")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete route api.test" }));
    expect(deleteProxyRoute).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete route api.test" }));
    await waitFor(() => expect(deleteProxyRoute).toHaveBeenCalledWith("r1"));
  });
});
