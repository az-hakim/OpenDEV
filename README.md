<div align="center">
  <img src="docs/assets/banner.svg" alt="OpenDEV — Local development, under control" width="100%" />

  <h3>One native desktop control panel for your local web stack.</h3>

  <p>
    Run managed services, serve <code>*.test</code> sites with Caddy, install verified runtimes,
    inspect webhooks, snapshot projects, and keep your machine clean — all from a fast
    <strong>Rust + Tauri 2 + React</strong> desktop app for Windows, macOS, and Linux.
  </p>

  <p>
    <a href="https://github.com/az-hakim/OpenDEV/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/az-hakim/OpenDEV/ci.yml?style=flat-square&label=CI&logo=githubactions&logoColor=white" alt="CI status" />
    </a>
    <a href="https://github.com/az-hakim/OpenDEV/releases">
      <img src="https://img.shields.io/github/v/release/az-hakim/OpenDEV?include_prereleases&style=flat-square&label=release&color=38bdf8" alt="Latest release" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-8b5cf6?style=flat-square" alt="MIT License" />
    </a>
    <a href="https://www.rust-lang.org/">
      <img src="https://img.shields.io/badge/Rust-stable-orange?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
    </a>
    <a href="https://tauri.app/">
      <img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
    </a>
    <a href="https://react.dev/">
      <img src="https://img.shields.io/badge/React-18-61DAFB?style=flat-square&logo=react&logoColor=0b1220" alt="React 18" />
    </a>
    <a href="https://www.typescriptlang.org/">
      <img src="https://img.shields.io/badge/TypeScript-5-3178C6?style=flat-square&logo=typescript&logoColor=white" alt="TypeScript" />
    </a>
  </p>
</div>

---

## ⬇️ Download OpenDEV

<p align="center">
  <a href="https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_x64-setup.exe">
    <img src="https://img.shields.io/badge/Windows-Download%20.exe-0078D6?style=for-the-badge&logo=windows11&logoColor=white" alt="Download for Windows" />
  </a>
  <a href="https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_aarch64.dmg">
    <img src="https://img.shields.io/badge/macOS-Apple%20Silicon-111111?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS Apple Silicon" />
  </a>
  <a href="https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_x64.dmg">
    <img src="https://img.shields.io/badge/macOS-Intel-444444?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS Intel" />
  </a>
</p>
<p align="center">
  <a href="https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_amd64.deb">
    <img src="https://img.shields.io/badge/Ubuntu%20%2F%20Debian-.deb-E95420?style=for-the-badge&logo=ubuntu&logoColor=white" alt="Download .deb" />
  </a>
  <a href="https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_amd64.AppImage">
    <img src="https://img.shields.io/badge/Linux-AppImage-6C4AB6?style=for-the-badge&logo=linux&logoColor=white" alt="Download AppImage" />
  </a>
  <a href="https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV-0.1.0-1.x86_64.rpm">
    <img src="https://img.shields.io/badge/Fedora-.rpm-51A2DA?style=for-the-badge&logo=fedora&logoColor=white" alt="Download Fedora .rpm" />
  </a>
  <a href="https://github.com/az-hakim/OpenDEV/releases">
    <img src="https://img.shields.io/badge/All%20releases-View%20on%20GitHub-0f172a?style=for-the-badge&logo=github&logoColor=white" alt="View all releases" />
  </a>
</p>

| Platform | Primary installer | More formats |
|---|---|---|
| **Windows 10/11** | [NSIS `.exe`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_x64-setup.exe) | [`.msi`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_x64_en-US.msi) |
| **macOS — Apple Silicon** | [`.dmg`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_aarch64.dmg) | [`.app.tar.gz`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_aarch64.app.tar.gz) |
| **macOS — Intel** | [`.dmg`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_x64.dmg) | [`.app.tar.gz`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_x64.app.tar.gz) |
| **Ubuntu / Debian** | [`.deb`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_amd64.deb) | [`.AppImage`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV_0.1.0_amd64.AppImage) |
| **Fedora** | [`.rpm`](https://github.com/az-hakim/OpenDEV/releases/download/v0.1.0/OpenDEV-0.1.0-1.x86_64.rpm) | |

> [!NOTE]
> `v0.1.0` is the current pre-release. See the [releases page](https://github.com/az-hakim/OpenDEV/releases) for newer builds.

---

## ✨ What's inside

| | Feature | What it does |
|---|---|---|
| 🖥️ | **Live dashboard** | CPU, RAM, disk, uptime, service counts, and a system health score at a glance. |
| ⚙️ | **Process supervisor** | Starts, stops, logs, and restarts managed processes with PID tracking and clean shutdown (Unix process groups / Windows Job Objects). |
| 🌐 | **Sites & Caddy** | Registers local `*.test` sites, manages per-site PHP/Node versions, and generates a localhost-only Caddyfile that reloads on changes. |
| 🔀 | **Reverse proxy manager** | Routes any valid `*.test` domain to a localhost upstream with one rule. |
| 📦 | **Runtime App Store** | Installs PHP 7.4–8.5, Node.js 16–26, and Caddy 2.11.9 from a manifest with SHA-256 verification before extraction. |
| 🧰 | **Dev Tools** | A dedicated installer for Composer, pnpm, Bun (with `bunx`), Yarn, and Deno — verified downloads, progress bar, default version selection, and one-click uninstall. |
| 🗄️ | **ORM Tools** | Detects Prisma, Drizzle, TypeORM, Sequelize, MikroORM, and Knex in registered sites; runs allow-listed schema diff, migration, and seed actions with the project-local or managed global CLI, plus global ORM CLI installers under OpenDEV's app-data prefix. |
| 🛠️ | **Port monitor** | Shows live TCP listeners with owning processes and lets you stop a conflicting process. |
| 🧪 | **HTTP client** | Sends requests with custom method, headers, and body; shows status, timings, and a stream-capped response. |
| 🪝 | **Webhook inspector** | Opens a local capture endpoint and shows the newest 200 requests with headers and bodies (1 MB cap). |
| 🗂️ | **Site snapshots** | Zips a site into the backups folder — skipping `node_modules`, `vendor`, and `.git` — and restores with two-click confirmation. |
| 🔐 | **`.env` manager** | Edits site `.env` files while preserving comments, order, and `export` prefixes; validates keys and writes atomically. |
| 🧩 | **Profiles & Git clone** | Exports/imports portable `devpanel.json` profiles and clones repositories directly into the projects folder. |
| 🩺 | **Config doctor** | Runs read-only checks for document roots, `.test` DNS resolution, proxy upstreams, and installed runtimes. |
| 🧳 | **Migration Assistant** | Discovers projects from Herd, XAMPP, Laragon, and WAMP; copies by default and never deletes the source. |

> **Roadmap:** hosts editor, local DNS/TLS automation, LAN sharing, scaffolding, DB GUI, and more are tracked in [`docs/EXTRA_TOOLS.md`](docs/EXTRA_TOOLS.md).

---

## 🏗️ Architecture

```mermaid
flowchart LR
    UI["React 18 UI<br/>Tailwind · shadcn/ui · TanStack Query"] --> IPC["Typed IPC<br/>tauri-specta"]
    IPC --> APP["Tauri 2 shell<br/>commands · events · tray"]
    APP --> CORE["devpanel-core<br/>models · SQLite · .env · snapshots"]
    APP --> SVC["devpanel-services<br/>supervisor · log streams"]
    APP --> RT["devpanel-runtimes<br/>manifest · SHA-256 installs"]
    APP --> NET["devpanel-net<br/>Caddyfile · proxy config"]
    APP --> DB["devpanel-db<br/>database helpers"]
    APP --> MIG["devpanel-migrate<br/>legacy stack discovery"]
    SVC --> PLAT["devpanel-platform<br/>OS traits · process groups"]
    RT --> PLAT
    NET --> PLAT
    CORE --> PLAT
    UI -. "never touches the OS" .-> IPC

    classDef ui fill:#0ea5e9,stroke:#0284c7,color:#ffffff
    classDef core fill:#8b5cf6,stroke:#7c3aed,color:#ffffff
    classDef native fill:#0f766e,stroke:#0d9488,color:#ffffff
    class UI,IPC ui
    class CORE,SVC,RT,NET,DB,MIG core
    class APP,PLAT native
```

<details>
<summary><strong>Repository layout</strong></summary>

```text
OpenDEV/
├── src/                         # React 18 + TypeScript + Tailwind UI
│   ├── pages/                   # Overview, Services, Sites, Proxy, Runtimes, Webhooks, ...
│   ├── components/              # Layout shell and UI primitives
│   ├── hooks/                   # TanStack Query data hooks
│   ├── lib/ipc.ts               # Sole typed IPC gateway
│   └── bindings.ts              # Generated by tauri-specta
└── src-tauri/
    ├── src/                     # Thin Tauri shell: commands, events, tray, state
    └── crates/
        ├── devpanel-core/       # Models, SQLite, validation, .env, snapshots
        ├── devpanel-platform/   # OS traits and Windows/macOS/Linux implementations
        ├── devpanel-services/   # Process supervisor and log streaming
        ├── devpanel-runtimes/   # Manifest parsing and verified installs
        ├── devpanel-net/        # Caddyfile generation and proxy validation
        ├── devpanel-db/         # Database helpers
        └── devpanel-migrate/    # Legacy stack discovery
```

</details>

---

## 🚀 Development

**Prerequisites:** Rust stable, Node.js 20+, npm, Git, and the Tauri 2 system dependencies listed in [`REQUIREMENTS.md`](REQUIREMENTS.md).

```bash
# Install frontend dependencies
npm install

# Run the desktop app in development mode
npm run tauri dev

# Build a production installer for the current OS
npm run tauri build
```

### Quality gates

```bash
# Frontend
npm run lint && npm run typecheck && npm test && npm run build

# Rust
cd src-tauri
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## 📦 Packaging & CI/CD

Every push and pull request runs the cross-platform CI matrix (`ubuntu-latest`, `windows-latest`, `macos-latest`) with formatting, Clippy, tests, and the frontend build. Tagged `v*` releases publish installers automatically:

| OS | Package targets |
|---|---|
| **Windows** | `.msi`, NSIS `.exe` |
| **macOS** | `.dmg`, `.app` (`aarch64` and `x86_64`) |
| **Fedora** | `.rpm` |
| **Ubuntu / Debian** | `.deb`, `.AppImage` |

---

## 🤝 Contributing

Contributions, bug reports, and ideas are welcome — see [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md). Security issues should follow [`SECURITY.md`](SECURITY.md).

## 📄 License

Released under the [MIT License](LICENSE).

<div align="center">
  <sub>Built with Rust, Tauri 2, React, TypeScript, and a lot of localhost.</sub>
</div>
