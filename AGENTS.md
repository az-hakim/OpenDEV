# AGENTS.md — OpenDEV

A cross-platform local development environment and control panel named "OpenDEV" (think Herd + Laragon + XAMPP + many other in one app).
Built with **Rust + Tauri 2 + React/TypeScript**. Targets: **Windows 10/11, macOS (Apple Silicon), Fedora Linux** and Ubuntu Linux.

Read this file fully before writing code. Read `REQUIREMENTS.md` for the feature spec and toolchain.

---

## 1. Mission

Give a developer one app to:
- Run local services (Caddy, MySQL/MariaDB, PostgreSQL, Redis, Mailpit)
- Install and switch PHP (7.4–8.5) and Node.js (16–26) versions
- Serve projects on `*.test` domains with HTTPS
- Share a site publicly via Cloudflare Tunnel
- Detect and resolve port conflicts with XAMPP/IIS/Herd/etc.
- Migrate projects from Herd, XAMPP, Laragon, WAMP
- Manage per-site config: PHP/Node version, Xdebug, cron, backups, `.env`

## 2. Tech stack (do not swap without asking)

| Layer | Choice |
|---|---|
| Shell | Tauri 2 |
| Backend | Rust (stable, edition 2021+), tokio |
| Frontend | React 18 + TypeScript (strict) + Vite |
| UI | Tailwind CSS + shadcn/ui + lucide-react |
| Frontend state | TanStack Query (server state), Zustand (UI state) |
| App database | SQLite via `rusqlite` or `sqlx` (pick one, stay consistent) |
| IPC | Tauri commands + events, typed with `specta`/`tauri-specta` |

## 3. Repository layout

```
devpanel/
├── AGENTS.md
├── REQUIREMENTS.md
├── package.json
├── src/                      # React frontend
│   ├── pages/                # Dashboard, Sites, Services, Databases, Mail, Logs, AppStore, Settings
│   ├── components/
│   ├── hooks/
│   ├── lib/ipc.ts            # ONLY place that calls invoke()
│   └── bindings.ts           # generated, never hand-edited
└── src-tauri/
    ├── Cargo.toml            # workspace
    ├── tauri.conf.json
    ├── capabilities/         # least-privilege Tauri permissions
    ├── src/                  # thin app crate: commands, events, tray
    └── crates/
        ├── devpanel-core/        # domain types, config, SQLite, errors
        ├── devpanel-platform/    # OS abstraction (cfg windows/macos/linux)
        ├── devpanel-services/    # process supervisor, health checks
        ├── devpanel-runtimes/    # PHP/Node installer, version manager
        ├── devpanel-net/         # DNS, reverse proxy config, certs, tunnel
        ├── devpanel-db/          # MySQL/Postgres/Redis helpers, backups
        └── devpanel-migrate/     # Herd/XAMPP/Laragon/WAMP importers
```

## 4. Commands

```bash
npm install                      # frontend deps
npm run tauri dev                # run app in dev mode
npm run tauri build              # production bundle for the current OS
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint && npm run typecheck && npm test
```

**Definition of done for any change:** fmt, clippy (zero warnings), tests, and typecheck all pass. Never claim something works without running it.

## 5. Architecture rules

1. **Platform code lives only in `devpanel-platform`.** Behind traits (`HostsEditor`, `ServiceController`, `TrustStore`, `Elevation`, `DnsResolverConfig`), with `#[cfg(target_os = "...")]` modules. No `cfg(windows)` scattered elsewhere.
2. **Paths:** never hardcode. Use the `directories` crate. Use `PathBuf` and `join`, never string concatenation or `/` literals.
   - Windows: `%APPDATA%\DevPanel` / macOS: `~/Library/Application Support/DevPanel` / Linux: `~/.local/share/devpanel`
3. **Errors:** `thiserror` in library crates, `anyhow` only in the app crate. Errors crossing IPC must be serializable with a stable `code` plus a human `message`. No `unwrap()`/`expect()` outside tests.
4. **Async:** tokio everywhere. Never block the async runtime; wrap blocking IO in `spawn_blocking`.
5. **Process supervision:** every child process gets stdout/stderr captured to a log file, a PID record, a health check, and a restart policy. Children must die with the app (Windows Job Objects, Unix process groups). No orphaned MySQL.
6. **Frontend never touches the OS.** It calls typed commands in `lib/ipc.ts`. Long operations (downloads, installs) emit progress events.
7. **Idempotency + rollback:** anything that changes the system (hosts, DNS, certs, stopping another service) records a before-state in SQLite so it can be restored. This powers Conflict Guard.
8. **Network binding:** all managed services bind to `127.0.0.1` only.

## 6. Privileged operations (read carefully)

Elevation is the riskiest part. Rules:

- The app itself **never runs as admin/root**.
- Elevated actions go through a small, separate helper invocation with a fixed allow-list of operations (no arbitrary command execution).
  - Windows: UAC prompt (`runas`)
  - macOS: `osascript ... with administrator privileges` (upgrade to a privileged helper later)
  - Linux: `pkexec` (polkit)
- Prefer **not** editing the hosts file. Preferred approach for `*.test`:
  - Run a tiny local DNS resolver (`hickory-server`) on `127.0.0.1:<port>`
  - Point the OS at it for the `.test` domain only:
    - macOS: `/etc/resolver/test`
    - Fedora: `systemd-resolved` routing domain via `resolvectl` (`~test`)
    - Windows: NRPT rule (`Add-DnsClientNrptRule`)
  - Hosts-file editing remains as a fallback, with a marked block (`# >>> DevPanel >>>` … `# <<< DevPanel <<<`) so it can be removed cleanly.
- Local HTTPS: generate a local CA with `rcgen`, install into the OS trust store:
  - Windows: `certutil` / Cert store · macOS: `security add-trusted-cert` · Fedora: `/etc/pki/ca-trust/source/anchors/` + `update-ca-trust`
  - Private keys stay in the app data dir with user-only permissions.

## 7. Platform-specific gotchas

**Windows**
- Use the MSVC toolchain. Ship via NSIS or MSI. WebView2 bootstrapper must be included.
- Stop/start other services via the Service Control Manager (IIS, MySQL80, etc.).
- Redis has no official Windows build: use Memurai or a maintained fork/Valkey build and document the licence.
- Handle paths with spaces and long paths; never assume `C:\`.

**macOS**
- Build `aarch64-apple-darwin` and `x86_64-apple-darwin` (or universal). Must be code-signed and notarized for distribution.
- Other services may be managed by `brew services` or `launchctl`.
- Ports below 1024 need a privileged approach; default to 80/443 via helper or use high ports with a documented redirect.

**Fedora**
- Target RPM (primary) and AppImage (secondary). Tauri needs `webkit2gtk4.1`.
- SELinux is enforcing by default: bundled binaries and data dirs must work without disabling it. Test with enforcing mode on.
- `firewalld` may block LAN/tunnel access; do not touch it silently.
- Ports below 1024: use `net.ipv4.ip_unprivileged_port_start` or `setcap cap_net_bind_service` on the proxy binary, requested through elevation with explicit user consent.
- Check for existing `httpd`, `mariadb`, `postgresql` systemd units in Conflict Guard.

## 8. Feature behaviours to preserve

- **Conflict Guard:** on service start, find the process holding the port (use the `listeners` or `netstat2` crate), identify the owner (XAMPP, IIS, Herd, systemd unit), offer to stop it, record previous state, and restore it when DevPanel stops the service or exits (user-configurable).
- **Migration Assistant:** detect Herd, XAMPP, Laragon, WAMP install folders. **Copy by default, move only on explicit choice.** Never delete the source. MySQL migration = dump from old instance, import into new.
- **Runtime App Store:** versions come from a signed/hashed JSON manifest. Always verify SHA-256 before extracting. Installs go to the app data dir, never system dirs.
- **Per-site config:** each site stores PHP/Node version, Xdebug on/off, env vars, cron jobs, backup schedule. Cron is run by the app's own scheduler (cross-platform), not OS cron.
- **Public Share:** Cloudflare Quick Tunnels via a managed `cloudflared` binary. No account required. Show the URL; kill the tunnel on stop.
- **Everything tested inside the app:** the original author tested each feature in the running app, not only in code. Do the same.

## 9. Security checklist (every PR)

- [ ] No arbitrary-command IPC endpoint
- [ ] Tauri capabilities limited to what the window needs; strict CSP
- [ ] User input never concatenated into shell strings (use `Command::args`)
- [ ] Downloads verified by SHA-256 (and signature where available)
- [ ] No secrets in logs; `.env` editor preserves comments and does not upload anything
- [ ] Services bound to localhost
- [ ] Elevated helper only accepts allow-listed operations

## 10. Code style

- Rust: `rustfmt` defaults, clippy clean, small modules, doc comments on public items, `tracing` for logs (no `println!`).
- TypeScript: strict mode, no `any`, functional components, hooks for logic, one component per file.
- UI: dark/light, keyboard accessible, show loading/empty/error states for every list. Match the dashboard layout: sidebar (Overview, Services, Sites, Databases, Mail, Logs, App Store, System), top search, system health badge.
- Commits: Conventional Commits (`feat:`, `fix:`, `chore:`).

## 11. Testing

- Unit tests for parsing (`.env`, hosts block, port-owner detection, manifest verification).
- Integration tests for the supervisor using a dummy child process.
- Platform trait tests behind `cfg`, plus mocks so CI on any OS runs the core logic.
- CI matrix builds all three OS targets on every PR (see `REQUIREMENTS.md`).
- Manual QA script per release: install, start every service, create site, open HTTPS, share tunnel, trigger a port conflict, migrate a Laragon project, uninstall cleanly.

## 12. Agent working agreement

- Work in small, reviewable steps; one feature per branch.
- Ask before adding a new dependency, changing the stack, or touching privileged code.
- When a requirement is ambiguous, state your assumption in the PR description.
- Don't invent download URLs or version numbers: read them from the manifest or ask.
- Never disable SELinux, firewalls, or antivirus as a "fix".
- After each task, report: what changed, how you tested it, what remains.

## 13. Build order

Follow the milestone order in `REQUIREMENTS.md` §6. Do not start Milestone N+1 until N passes its acceptance criteria on all three OSes.
