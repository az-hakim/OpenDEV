import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OrmToolsPage } from "./OrmToolsPage";

const { runOrmAction, installGlobalOrm, uninstallGlobalOrm } = vi.hoisted(() => ({
  runOrmAction: vi.fn().mockResolvedValue({
    kind: "prisma",
    action: "generate",
    success: true,
    exit_code: 0,
    stdout: "Generated Prisma Client",
    stderr: "",
  }),
  installGlobalOrm: vi.fn().mockResolvedValue({
    kind: "knex",
    action: "install",
    success: true,
    exit_code: 0,
    stdout: "added 23 packages",
    stderr: "",
  }),
  uninstallGlobalOrm: vi.fn().mockResolvedValue({
    kind: "prisma",
    action: "uninstall",
    success: true,
    exit_code: 0,
    stdout: "removed 1 package",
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
        cli_source: "project",
        config_files: ["prisma/schema.prisma"],
        seed_script: null,
        faker_seeding: false,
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
        cli_source: null,
        config_files: ["drizzle.config.ts"],
        seed_script: "db:seed",
        faker_seeding: true,
        actions: [
          {
            id: "generate",
            label: "Generate migration",
            description: "Generate SQL migrations from the Drizzle schema.",
            requires_confirmation: false,
          },
          {
            id: "run-seed",
            label: "Run seed script",
            description: "Run the project's db:seed or seed npm script.",
            requires_confirmation: true,
          },
        ],
      },
    ]),
    runOrmAction,
    listGlobalOrms: vi.fn().mockResolvedValue([
      {
        kind: "prisma",
        package: "prisma",
        installed: true,
        version: "7.10.1",
      },
      {
        kind: "knex",
        package: "knex",
        installed: false,
        version: null,
      },
    ]),
    installGlobalOrm,
    uninstallGlobalOrm,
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

  it("disables CLI actions when the project-local CLI is missing but still allows seed scripts", async () => {
    renderPage();

    expect(
      await screen.findByRole("button", { name: "Generate migration for Legacy" })
    ).toBeDisabled();
    expect(screen.getByRole("button", { name: "Run seed script for Legacy" })).toBeEnabled();
    expect(screen.getByText("CLI missing")).toBeInTheDocument();
    expect(screen.getByText("Faker seed")).toBeInTheDocument();
  });

  it("installs global ORM CLIs and requires confirmation before uninstalling", async () => {
    renderPage();

    fireEvent.click(await screen.findByRole("button", { name: "Install global Knex" }));
    await waitFor(() => expect(installGlobalOrm).toHaveBeenCalledWith("knex"));
    expect(await screen.findByText("added 23 packages")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Uninstall global Prisma" }));
    expect(uninstallGlobalOrm).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm uninstall global Prisma" }));
    await waitFor(() => expect(uninstallGlobalOrm).toHaveBeenCalledWith("prisma"));
  });
});
