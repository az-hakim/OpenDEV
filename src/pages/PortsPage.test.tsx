import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { PortsPage } from "./PortsPage";

const { killPortProcess } = vi.hoisted(() => ({
  killPortProcess: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    listListeningPorts: vi.fn().mockResolvedValue([
      { address: "127.0.0.1", port: 3000, pid: 4242, process_name: "node" },
    ]),
    killPortProcess,
  },
}));

describe("PortsPage", () => {
  it("requires a second click before killing a listener", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <PortsPage />
      </QueryClientProvider>
    );

    expect(await screen.findByText("node")).toBeInTheDocument();
    const kill = screen.getByRole("button", { name: "Kill process on port 3000" });

    fireEvent.click(kill);
    expect(killPortProcess).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Kill process on port 3000" })).toHaveTextContent(
      "Confirm kill"
    );

    fireEvent.click(kill);
    await waitFor(() => expect(killPortProcess).toHaveBeenCalledWith(4242));
  });
});
