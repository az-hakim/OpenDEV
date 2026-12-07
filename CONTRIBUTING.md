# Contributing to OpenDEV

Thank you for helping build OpenDEV!

## Prerequisites

- **Rust** (stable, edition 2021+) via `rustup`
- **Node.js** 20+ and `npm`
- **Tauri 2** prerequisites for your OS (see `REQUIREMENTS.md`)

## Development Workflow

```bash
# Install frontend dependencies
npm install

# Run in development mode
npm run tauri dev

# Run checks before opening a PR
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run typecheck
npm test
```

## Architecture Guidelines

Please read `AGENTS.md` before making changes:
1. Keep OS-specific code inside `src-tauri/crates/devpanel-platform`.
2. Never use `unwrap()` or `expect()` outside tests.
3. Keep frontend IPC strictly inside `src/lib/ipc.ts` (backed by generated `src/bindings.ts`).
4. Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `chore:`, `docs:`, `ci:`).
