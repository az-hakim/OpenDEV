import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { EnvPage } from "./EnvPage";

const { listSites, readSiteEnv, saveSiteEnv } = vi.hoisted(() => ({
  listSites: vi.fn().mockResolvedValue([
    { id: "s1", name: "Shop", domain: "shop.test" },
    { id: "s2", name: "Api", domain: "api.test" },
  ]),
  readSiteEnv: vi.fn().mockResolvedValue({
    path: "/srv/shop/.env",
    exists: true,
    variables: [{ key: "DB_PORT", value: "3306" }],
  }),
  saveSiteEnv: vi.fn().mockImplementation((siteId: string, variables: unknown) =>
    Promise.resolve({ path: `/srv/${siteId}/.env`, exists: true, variables })
  ),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: { listSites, readSiteEnv, saveSiteEnv },
}));

describe("EnvPage", () => {
  it("loads a site's variables and saves edits", async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false } },
    });
    render(
      <QueryClientProvider client={client}>
        <EnvPage />
      </QueryClientProvider>
    );

    const input = await screen.findByLabelText("Variable value 1");
    expect(input).toHaveValue("3306");
    expect(readSiteEnv).toHaveBeenCalledWith("s1");

    fireEvent.change(input, { target: { value: "3307" } });
    fireEvent.click(screen.getByRole("button", { name: "Save .env" }));

    await waitFor(() =>
      expect(saveSiteEnv).toHaveBeenCalledWith("s1", [{ key: "DB_PORT", value: "3307" }])
    );
  });
});
