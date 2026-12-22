# Security Policy

FastManager is a local desktop download manager. It runs entirely on your
machine: the only network listener is an optional HTTP bridge bound to
`127.0.0.1` for the browser extension, protected by a per-install token.

## Supported versions

| Version | Supported |
|---|---|
| 1.x (latest release) | ✅ |
| older builds | ❌ |

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Report privately through one of these channels:

1. **GitHub Security Advisories** — go to
   <https://github.com/l2place/FastManager/security/advisories/new> and submit a
   draft advisory (preferred; keeps the details private and gives credit).
2. If advisories are unavailable, contact the maintainer
   [@l2place](https://github.com/l2place) directly on GitHub.

Please include:

- FastManager version and operating system
- A description of the issue and the impact
- Step-by-step reproduction (proof of concept, request, log or screenshot)
- Any suggested fix if you have one

You can expect an initial acknowledgment within a few days. Fixes are released
as a new version; reporters are credited in the release notes unless they prefer
otherwise.

## Scope

In scope:

- The desktop application (Rust backend, Tauri commands, frontend)
- The local browser bridge on `127.0.0.1` and its token authentication
- The browser extensions in `browser-extension/` and the native messaging host
- Release artifacts and the build workflow

Out of scope:

- Third-party websites or trackers you download from
- Features that require legitimate credentials you do not own
- Denial-of-service against your own machine while downloading intentionally huge files
- Issues in dependencies that are already publicly disclosed — report those upstream and open a regular issue here so we can update

## Built-in protections (for reference)

- Local bridge binds loopback only; every call except `/ping` requires the API token (constant-time compare). The token can be rotated in Settings → Advanced.
- Proxy passwords are stored separately from settings and encrypted with Windows DPAPI on Windows.
- Filenames are sanitised; archive extraction rejects path traversal and caps entry count and size.
- Existing files are only replaced according to the configured overwrite rule; torrent re-adds verify existing data piece by piece.
- Downloads are only started by explicit user action (paste a link, click a file, right-click menu or extension).
