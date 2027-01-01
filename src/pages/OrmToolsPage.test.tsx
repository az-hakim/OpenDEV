import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OrmToolsPage } from "./OrmToolsPage";

const { runOrmAction } = vi.hoisted(() => ({
  runOrmAction: vi.fn().mockResolvedValue({
    kind: "prisma",
    action: "generate",
    success: true,
    exit_code: 0,
    stdout: "Generated Prisma Client",
    stderr: "",
  }),
}));

vi.mock("@/lib/ipc", () => ({
  ipc: {
    listSiteOrms: vi.fn().mockResolvedValue([
      {
        site_id: "site-1",
        site_name: "Shop",
        site_path: "/projects/shop",
        kind: "prisma",
        cli_version: "8.0.2",
        cli_installed: true,
        config_files: ["prisma/schema.prisma"],
        actions: [
          {
            id: "generate",
            label: "Generate client",
            description: "Regenerate the Prisma client from the schema.",
            requires_confirmation: false,
          },
          {
            id: "migrate-deploy",
            label: "Apply migrations",
            description: "Apply pending Prisma migrations to the database.",
            requires_confirmation: true,
          },
        ],
      },
      {
        site_id: "site-2",
        site_name: "Legacy",
        site_path: "/projects/legacy",
        kind: "drizzle",
        cli_version: "0.31.11",
        cli_installed: false,
        config_files: ["drizzle.config.ts"],
        actions: [
          {
            id: "generate",
            label: "Generate migration",
            description: "Generate SQL migrations from the Drizzle schema.",
            requires_confirmation: false,
          },
        ],
      },
    ]),
    runOrmAction,
  },
}));

function renderPage() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  return render(
    <QueryClientProvider client={client}>
      <OrmToolsPage />
    </QueryClientProvider>
  );
}

describe("OrmToolsPage", () => {
  it("runs safe actions directly and requires confirmation for destructive ones", async () => {
    renderPage();

    const generate = await screen.findByRole("button", { name: "Generate client for Shop" });
    fireEvent.click(generate);
    await waitFor(() =>
      expect(runOrmAction).toHaveBeenCalledWith("site-1", "prisma", "generate")
    );
    expect(await screen.findByText("Generated Prisma Client")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Apply migrations for Shop" }));
    expect(runOrmAction).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Confirm Apply migrations for Shop" }));
    await waitFor(() =>
      expect(runOrmAction).toHaveBeenLastCalledWith("site-1", "prisma", "migrate-deploy")
    );
  });

  it("disables actions when the project-local CLI is missing", async () => {
    renderPage();

    expect(
      await screen.findByRole("button", { name: "Generate migration for Legacy" })
    ).toBeDisabled();
    expect(screen.getByText("CLI missing")).toBeInTheDocument();
  });
});
