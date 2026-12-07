import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WebhooksPage } from "./WebhooksPage";

const { getWebhookStatus, listWebhookRequests, startWebhookListener } = vi.hoisted(() => ({
  getWebhookStatus: vi.fn().mockResolvedValue({
    listening: false,
    port: 0,
    url: "",
  }),
  listWebhookRequests: vi.fn().mockResolvedValue([
    {
      id: "w1",
      method: "POST",
      path: "/hooks/test",
      headers: [{ name: "Content-Type", value: "application/json" }],
      body: '{"ok":true}',
      size: 11,
      received_at: "2026-12-07T00:00:00Z",
    },
  ]),
  startWebhookListener: vi.fn().mockResolvedValue({
    listening: true,
    port: 4040,
    url: "http://127.0.0.1:4040",
  }),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    getWebhookStatus,
    listWebhookRequests,
    startWebhookListener,
    stopWebhookListener: vi.fn(),
    clearWebhookRequests: vi.fn(),
    deleteWebhookRequest: vi.fn(),
  },
}));

describe("WebhooksPage", () => {
  it("lists captures, shows details, and starts the listener", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <WebhooksPage />
      </QueryClientProvider>
    );

    fireEvent.click(await screen.findByRole("button", { name: /\/hooks\/test/ }));
    expect(await screen.findByText('{"ok":true}')).toBeInTheDocument();
    expect(screen.getByText("Content-Type:")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    await waitFor(() => expect(startWebhookListener).toHaveBeenCalledWith(4040));
  });
});
