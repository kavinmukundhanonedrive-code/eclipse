# ECLIPSE OS

A Linux-based operating system with a purpose-built desktop environment and an
integrated, permission-bounded intelligence layer. Not a theme, not a mockup, not a
chatbot wrapper — an actual distribution built on Debian.

**Current phase: 0 — Architecture & Reconnaissance (complete, pending owner review).**
No bootable image exists yet. This repository contains engineering decisions, not
marketing claims. See `docs/PROJECT_STATUS.md` for the honest state of every subsystem.

## TL;DR of Phase 0

- **Foundation:** Debian 13 (trixie) amd64; frozen Debian 12 (bookworm) i386 for the
  separate native 32-bit edition (Debian made i386 a partial architecture from trixie).
- **Desktop:** Wayland + KWin (reused compositor) + custom Qt6/QML shell, launcher,
  panel, notifications, settings, file manager.
- **Intelligence:** unprivileged per-user Rust daemon, llama.cpp local runtime,
  provider-agnostic cloud, deterministic routing — and an execution gateway that the
  model cannot bypass.
- **Safety invariant:** no AI process runs as root; consequential actions require
  explicit human approval; every mutation is audited and reversible where possible.

## See the shell now (design prototype)

A runnable web prototype of the desktop shell lives in `desktop/shell/prototype/` —
open `index.html` or serve it (`python -m http.server 8123`). It validates layout and
interaction against the design reference and demonstrates the L2 approval gate; metrics
and AI responses are simulated. It is the spec for the Qt6/QML shell, not the shipped
desktop. Numbered demo steps: `docs/demo-runbook.md`.

## Read this first

| Document | What it answers |
|---|---|
| [Phase 0 assessment](docs/architecture/phase-0-assessment.md) | Feasibility, environment, stack, resources, roadmap |
| [System architecture](docs/architecture/system-architecture.md) | Components, interfaces, trust boundaries |
| [ADRs](docs/decisions/) | Why Debian, why KWin+QML, why Rust, gateway & update design |
| [Dependency map](docs/architecture/dependency-map.md) | Every external component and pin |
| [Risk register](docs/architecture/risk-register.md) | Active risks and mitigations |
| [Threat model](docs/security/threat-model.md) | AI-specific threats and controls |
| [Test strategy](docs/testing/test-strategy.md) | Evidence rules, VM matrix, 2 GB methodology |
| [Dev environment](docs/development-environment.md) | Numbered host setup steps (start here to unblock Phase 1) |

## Repository layout

```
docs/            architecture, ADRs, security, testing, specifications
build/           image build recipes (debos), later
installer/       live image + Calamares config
kernel/          (reserved; no custom patches planned)
system/          hwd, services, power, networking, storage daemons
desktop/         compositor bridge, shell, launcher, panel, settings, files...
intelligence/    inference, routing, context, orchestration, gateway
compatibility/   windows (wine), android (waydroid), legacy32
packaging/       apt repo tooling, pins
scripts/         host checker + automation
tests/           unit, integration, hardware, security, performance
```

## Host readiness

```
bash scripts/check-host.sh
```

Exit code 0 means the development host can start Phase 1. Known blockers on the current
machine: VT-x disabled in BIOS, no WSL2/VM tooling — covered in
`docs/development-environment.md`. Storage is resolved: D: has 163 GB free and all
artifacts live under `D:\ECLIPSE`.

## Working rules

- Inspect before editing; preserve working code; small verifiable changes.
- No fabricated test results; states in `PROJECT_STATUS.md` require evidence.
- Secrets never enter source control or model context.
- Recommendations are not requirements until recorded in an ADR and ratified.

## License

Not yet decided (open decision O-2). Development proceeds, public distribution blocked
until resolved. Proposed: GPL-3.0-or-later for OS components, Apache-2.0 for SDK/schemas.
