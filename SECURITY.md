# Security Policy

## Reporting a Vulnerability

OpenDEV manages local development services, TLS certificates, local DNS rules, and privileged OS helpers. We take security issues seriously.

If you discover a security vulnerability, please **do not** open a public GitHub issue. Instead, report it privately via GitHub Security Advisories (`Security` -> `Advisories` -> `Report a vulnerability`) or contact the maintainers directly.

Please include:
- Description of the vulnerability and potential impact
- Affected OS (Windows, macOS, or Linux/Fedora) and version
- Step-by-step reproduction instructions

## Security Guarantees

- OpenDEV never runs its main GUI process as root/Administrator.
- Privileged actions (trust store installation, DNS routing configuration, unprivileged port binding) use an allow-listed helper only.
- Managed local services bind strictly to `127.0.0.1`.
- Downloaded runtimes and tools are verified via SHA-256 checksums before extraction.
- No telemetry is collected by default.
