# REQUIREMENTS.md — DevPanel

## 1. Toolchain per OS

### All platforms
- Rust stable (via `rustup`), `cargo`
- Node.js 20+ and npm (or pnpm)
- Tauri CLI 2: `cargo install tauri-cli --version "^2"` (or `@tauri-apps/cli` via npm)
- Git

### Windows 10/11
- Visual Studio Build Tools 2022 → "Desktop development with C++" workload
- Rust target: `stable-x86_64-pc-windows-msvc`
- WebView2 Runtime (preinstalled on Win 11)
- For MSI: WiX Toolset v3 · for NSIS: NSIS (Tauri downloads it automatically)

### macOS
- Xcode Command Line Tools: `xcode-select --install`
- Targets: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`
- Apple Developer account for signing + notarization (needed for distribution)

### Fedora
```bash
sudo dnf check-update
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file \
  libappindicator-gtk3-devel librsvg2-devel libxdo-devel rpm-build
sudo dnf group install "c-development"
```

## 2. Recommended Rust crates

| Purpose | Crate |
|---|---|
| App shell | `tauri`, `tauri-plugin-shell`, `tauri-plugin-fs`, `tauri-plugin-dialog`, `tauri-plugin-updater`, `tauri-plugin-single-instance`, `tauri-plugin-autostart` |
| Typed IPC | `specta`, `tauri-specta` |
| Async | `tokio` (full), `futures` |
| Serialization | `serde`, `serde_json`, `toml` |
| Errors / logs | `thiserror`, `anyhow`, `tracing`, `tracing-subscriber`, `tracing-appender` |
| Paths | `directories`, `which` |
| App DB | `rusqlite` (bundled) or `sqlx` (sqlite) |
| HTTP / downloads | `reqwest` (rustls, stream) |
| Archives | `zip`, `tar`, `flate2`, `xz2`, `zstd` |
| Hashing | `sha2`, `hex` |
| System stats | `sysinfo` |
| Process / ports | `listeners` or `netstat2`, `nix` (unix), `windows` crate (Job Objects, SCM) |
| File watching / logs | `notify` |
| DNS | `hickory-server`, `hickory-proto` |
| Certificates | `rcgen`, `rustls-pemfile` |
| SMTP catcher (optional, instead of bundling Mailpit) | `mailin-embedded`, `mail-parser` |
| Cron scheduling | `cron`, `chrono` |
| `.env` parsing | `dotenvy` or custom parser that preserves comments |
| DB clients (UI + backups) | `mysql_async` / `sqlx`, `tokio-postgres`, `redis` |
| Testing | `tempfile`, `assert_cmd`, `mockall`, `serial_test` |

## 3. Frontend packages

`react`, `react-dom`, `typescript`, `vite`, `tailwindcss`, `shadcn/ui` (+ `class-variance-authority`, `clsx`, `tailwind-merge`), `lucide-react`, `@tanstack/react-query`, `zustand`, `react-router-dom`, `recharts` (resource graph), `@tauri-apps/api`, `@tauri-apps/plugin-*`, `vitest`, `@testing-library/react`, `eslint`, `prettier`.

## 4. Bundled / downloaded binaries (managed by the app)

| Component | Source strategy | Notes |
|---|---|---|
| Caddy | Official releases | Reverse proxy + local HTTPS |
| PHP 7.4–8.5 | Windows: windows.php.net builds. macOS/Linux: static-php-cli style builds | Host a manifest with URLs + SHA-256 |
| Node.js 16–26 | nodejs.org `dist/` | Official checksums (SHASUMS256.txt) |
| MySQL / MariaDB | Official archives | Pick one default (MariaDB is simpler to bundle) |
| PostgreSQL | Official/EDB binaries or embedded-postgres builds | Verify licence per distribution |
| Redis | Linux/macOS: official source builds; Windows: Memurai or Valkey/Redis fork | Windows is the odd one out |
| Mailpit | Official releases | Or implement SMTP catcher in Rust |
| cloudflared | Official releases | For Public Share |
| Xdebug | Per PHP version | DLL on Windows, extension build on macOS/Linux |

Hard requirement: a **hosted `manifest.json`** (versions, URLs, SHA-256, OS/arch). The app never hardcodes download URLs.

## 5. Feature specification

### 5.1 Dashboard
CPU, RAM, disk, uptime; running/stopped/not-installed service counts; resource usage chart; system health score.

### 5.2 Services
Start/stop/restart per service, status, port, version, auto-start toggle, logs link.

### 5.3 Sites
- Add site from folder → `name.test` (or `*.shop.test` wildcard)
- Per-site: PHP or Node version, document root, HTTPS on/off, Xdebug, env vars, cron jobs, backups, request stats
- Open in browser, open in editor, open terminal

### 5.4 Databases
MySQL/MariaDB, PostgreSQL, Redis. Create/drop DB and users, import/export, quick connect info, launch GUI manager (optional embedded Adminer).

### 5.5 Mail
Local SMTP catcher, inbox UI (HTML / text / headers), clear all.

### 5.6 Logs
Live tail with filter, per-service and per-site, level colouring, open file location.

### 5.7 Runtime App Store
Browse installed / runtimes / web servers / databases / tools. Install, uninstall, set default, per-site override. Progress + checksum verification.

### 5.8 Local DNS + HTTPS
`.test` and `*.shop.test` without manual hosts edits, local CA, trust-store install, one-click repair.

### 5.9 Public Share
Cloudflare Quick Tunnel per site, copyable URL, stop button, auto-stop on quit.

### 5.10 Conflict Guard
Detect port owner, offer stop, remember and restore previous state.

### 5.11 Migration Assistant
Detect Herd, XAMPP, Laragon, WAMP → list projects → copy/move → import MySQL databases → register sites.

### 5.12 Developer utilities
Log viewer, `.env` editor, Mailpit, Caddy config view, tray menu, auto-update, launch at login.

## 6. Milestones (build in order)

| # | Milestone | Acceptance criteria |
|---|---|---|
| 0 | **Scaffold** | Tauri + React boots on Win/mac/Fedora; CI green; typed IPC working; tray icon |
| 1 | **Supervisor core** | Start/stop/restart a dummy process, logs captured, no orphans after app kill |
| 2 | **Runtime manager** | Download + verify + install one PHP and one Node version on all 3 OSes |
| 3 | **Caddy + Sites** | Create a site, served over HTTP on a high port; PHP-FPM/`php-cgi` or Node proxy works |
| 4 | **Local DNS + HTTPS** | `app.test` resolves and shows a trusted padlock on all 3 OSes |
| 5 | **Databases + Mail** | MariaDB, Postgres, Redis start/stop; Mailpit receives test mail |
| 6 | **Conflict Guard** | Occupy 80/3306 with XAMPP/system service; app detects, stops, restores |
| 7 | **Per-site config** | Xdebug toggle, env editor, cron runner, backup/restore |
| 8 | **Public Share** | Quick tunnel URL reachable from phone |
| 9 | **Migration Assistant** | Real Laragon + XAMPP project copied and working |
| 10 | **Release** | Signed installers, auto-update, install/uninstall clean on fresh VMs |

## 7. Packaging targets

| OS | Output |
|---|---|
| Windows | `.msi` and/or NSIS `.exe` (x86_64; ARM64 later) |
| macOS | `.dmg` + `.app`, universal or per-arch, signed + notarized |
| Fedora | `.rpm` (primary), `.AppImage` (secondary) |

Build **on each target OS** (or in CI runners); Tauri does not reliably cross-compile desktop bundles.

## 8. CI/CD (GitHub Actions)

- Matrix: `windows-latest`, `macos-latest` (arm64) + an Intel/universal job, and `ubuntu-latest` running inside a `fedora:latest` container for RPM builds.
- Use `tauri-apps/tauri-action` to build and attach artifacts to a draft GitHub Release.
- Cache `~/.cargo` and `target/` (`Swatinem/rust-cache`).
- Required secrets: `TAURI_SIGNING_PRIVATE_KEY` (+ password) for updater; Windows code-signing cert; Apple `APPLE_CERTIFICATE`, `APPLE_ID`, `APPLE_TEAM_ID`, app-specific password.
- PR checks: `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `npm run lint`, `typecheck`, `vitest`.

## 9. Non-functional requirements

- Cold start under 2 s; idle RAM under 150 MB (excluding managed services)
- No admin/root requirement for normal use; elevation only for DNS/trust/ports, with clear prompts
- Works offline once runtimes are installed
- Clean uninstall: removes DNS rules, trust-store CA, hosts block, tunnels
- Accessible, keyboard-navigable, dark/light themes
- Telemetry: none by default

## 10. Risks to plan for

- **Scope:** the original ~15k-line build was AI-assisted *and* human-reviewed feature by feature. Don't skip the testing half.
- **Redis on Windows** and **PHP 7.4 builds** need deliberate sourcing.
- **Privileged helper** per OS is the hardest 10% of the project.
- **SELinux/firewalld** on Fedora and **Gatekeeper/notarization** on macOS will bite late if not tested early.
- Licensing: verify redistribution terms for each bundled binary (MySQL, Memurai, EDB).
