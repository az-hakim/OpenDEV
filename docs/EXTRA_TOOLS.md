# Extra tools roadmap

Status of the requested "extra tools" list. `shipped` means a real command, SQLite or
filesystem work behind it, and at least one automated check; not a placeholder button.

Doing all of these at once would produce 45 half-features, so they ship in batches, in
milestone order. Anything touching elevation (hosts, DNS, certificates, ports below 1024)
waits for the allow-listed helper in REQUIREMENTS.md §6.

## Shipped

| Tool | Notes |
|---|---|
| Reverse proxy manager | Any `*.test` domain → localhost origin, for non-PHP/Node stacks. Routes appear in the generated Caddyfile. |
| Port monitor | Live TCP listener table with process name and a kill button. |
| HTTP request client | Method, URL, headers, body; status, headers, timing, streaming 1 MB body cap. |
| Config doctor (read-only) | Checks site document roots, `.test` DNS resolution, proxy upstreams, and installed runtime directories. |
| `devpanel.json` profiles | Export sites, proxy routes, default runtimes, and settings; import recreates them, skips duplicates, and reports runtime pins that are not installed. |
| One-click Git clone | Clone a repo into OpenDEV's projects folder, detect `public/`, and register the `.test` site. |
| Caddy service (vertical slice) | Caddy 2.11.9 installs from the signed-hash manifest for Linux/macOS/Windows (x86_64 and aarch64), starts under the supervisor with the generated Caddyfile on 127.0.0.1:8080/8443, reloads on site/proxy changes, keeps Caddy's CA/data under OpenDEV's data directory, and auto-starts when enabled. Other seeded services stay `not_installed` until their manifest artifacts exist; stale running state is reconciled on launch. |
| Dev tools installer | Dedicated **Dev Tools** view installs Composer 2.11.4, pnpm 12.29.0, Bun 1.4.5, Yarn 4.19.0, and Deno 2.9.10 from the SHA-256 verified manifest into OpenDEV's app data directory (Windows, macOS, Linux; x86_64 and aarch64). Composer installs as a `.phar` for use with the managed PHP runtime; Yarn installs the npm `cli-dist` bundle for use with the managed Node.js runtime; pnpm, Bun, and Deno install as standalone executables, zip extraction preserves Unix executable bits, and Bun installs a companion `bunx` alias. |
| Site snapshots | Zip a site folder into the backups directory (skips `node_modules`, `vendor`, `.git`, symlinks; caps at 50,000 files / 512 MiB) and restore it with a two-click confirm; snapshots remember the project path so restore still works after a site is removed. Restore refuses files that would land through a symlink. Not scheduled; local only. |
| Webhook inspector | Local `127.0.0.1` capture listener with start/stop and a port field; shows method, path, headers, body and size for the newest 200 requests. Chunked bodies are rejected, bodies are capped at 1 MB. |
| Per-site `.env` manager | Read and write a site's `.env` from the UI with comments, `export` prefixes, and line order preserved; rejects invalid or duplicate names, multi-line values, symlinked files, and files over 256 KB, and writes through a unique temp file (0600 on Unix, original kept if replacement fails). |
| ORM Tools | Detects Prisma, Drizzle, TypeORM, Sequelize, MikroORM, and Knex from each registered site's `package.json` and config files. Runs fixed allow-listed actions for all six ORMs with a project-local CLI or the managed global CLI, using the managed Node.js runtime or `node` on PATH: schema diffs (Prisma `migrate diff` <=7 / `db update --dry-run` 8+, Drizzle `export`, TypeORM `schema:log`, MikroORM `schema:update --dump`), migrations/status, and seeders (`prisma db seed`, Sequelize `db:seed:all`, MikroORM `seeder:run`, Knex `seed:run`, plus a project `db:seed`/`seed` npm script detected and marked when `@faker-js/faker` is installed). Write actions need two-click confirmation and output is capped at 64 KiB. Global ORM CLIs install/uninstall via npm into OpenDEV's app-data prefix (`orms/global`) with `--ignore-scripts`, never the system prefix; `npm` comes from the managed Node runtime or PATH. shortcut: global ORM packages rely on npm registry integrity over HTTPS instead of a manifest SHA-256, upgrade when ORM tarballs are published in the signed manifest. |

Earlier milestones also shipped: SHA-256 verified PHP/Node installs (App Store), the
process supervisor, and Caddyfile generation for sites.

## Next

| Tool | Why next |
|---|---|
| Hosts file editor | The marked-block helper exists; needs the elevated writer plus backup/restore UI. |
| LAN sharing (QR) | Reverse proxy already binds 127.0.0.1; needs a bind-mode switch and QR rendering. |
| Site scaffolding (Laravel, WordPress, Next.js) | Needs the package manager versions above; Composer, pnpm, Bun, Yarn, and Deno are shipped. |
| Embedded terminal | Needs a PTY crate and an explicit scope decision (it is arbitrary command execution). |
| DB GUI | Read-only table browser + query runner over the existing SQLite/MySQL/Postgres connections. |

## Later

- Webhook replay (the inspector captures, but re-sending a request is not implemented).
- Alternative tunnels: ngrok, Tailscale Funnel (external binaries, accounts).
- Python, Go, and Ruby runtimes (verified manifest entries per OS first).
- MongoDB, Meilisearch, Typesense, Elasticsearch, MinIO, RabbitMQ/NATS, Memcached
  (the supervisor is generic; each needs a verified artifact and health check).
- Queue/scheduler monitor, dump viewer, Xdebug/SPX flame graphs.
- SSL certificate viewer (waits for the local CA in Milestone 3).
- Scheduled and remote backups (Google Drive, S3); snapshots are manual and local only.
- Uninstall cleaner (waits for DNS/certificate management).
- Docker bridge, notifications, plugin manifest system, auto-update and changelog.

## Not planned

- **Java and .NET** — outside the target stacks in REQUIREMENTS.md §2; each adds a large
  installer surface with no shared code.
- **AI log explainer / config generator** — needs a model provider, API key storage, and a
  privacy decision about sending logs off-machine. No provider contract exists yet.
- **Migration version suggestions** — the importer copies projects today; suggesting a PHP
  version needs heuristics over framework files and should follow real migration testing.

## Rules for adding any of these

1. No hardcoded download URLs; manifest entries are verified by SHA-256.
2. Every privileged action goes through the allow-listed helper with a rollback record.
3. New services bind to `127.0.0.1` and are supervised with logs and a health check.
4. Each tool gets a test, and a manual run inside the app before release.
