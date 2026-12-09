# ECLIPSE OS — Project Status

Last updated: 2026-12-09 · Phase: **0 — Research & Architecture (complete, pending owner review)**

States: Not started · Under research · Designed · In development · Implemented · Tested · Validated · Blocked

## Subsystems

| Subsystem | State | Notes | Next milestone |
|---|---|---|---|
| Engineering assessment (Phase 0) | Tested | `docs/architecture/phase-0-assessment.md`; environment measured | Owner review |
| Repository structure | Implemented | dirs + docs + scripts | First commit |
| Foundation decision (Debian 2-track) | Designed | ADR-0001 | Ratify O-3 (32-bit scope) |
| Desktop stack decision (KWin+QML) | Designed | ADR-0002 | Prototype QML panel after Phase 1 |
| Intelligence runtime decision | Designed | ADR-0003 | Skeleton daemon Phase 3 |
| Gateway decision | Designed | ADR-0004 | Unit skeleton + schema E3 |
| Storage/update decision | Designed | ADR-0005 | Implement in Phase 1 |
| Threat model | Designed | v0.1 | Expand at Phase 3 gate |
| Test strategy | Designed | `docs/testing/test-strategy.md` | VM matrix setup |
| Dev environment readiness | **Blocked** | VT-x firmware off; no WSL/VM tooling. Storage resolved: D: has 163 GB free → artifacts on `D:\ECLIPSE` | User setup (see dev-environment.md) |
| Host readiness checker | Implemented | `scripts/check-host.sh` | Run after setup |
| Bootable amd64 image (Phase 1) | Designed | debos recipe `images/probe-amd64.yaml`: trixie minbase, btrfs root, GRUB BIOS, zram 25%, serial console; probe overlay auto-login. Build needs Linux + KVM (WSL blocked) | Build + boot at 2048 MB, record baseline |
| Legacy 32-bit edition (Phase 5) | Under research | bookworm i386 frozen-stack policy | Phase 5 planning |
| Desktop shell MVP (Phase 2) | Not started | blocked by Phase 1 gate | — |
| Desktop shell prototype (web) | Implemented · visual-tested | Design validation + interaction spec for the QML port; scripted stub AI, simulated metrics. See `docs/demo-runbook.md` | Port to Qt6/QML after Phase 1 |
| Intelligence core (Phase 3) | Tested (session skeleton) | `intelligence/daemon` (eclipse-intelligenced): strict model wire protocol (1 turn object, ≤4 proposals, fenced or bare JSON), provider trait + scripted provider, proposals handed to eclipse-gate; 9 tests green; no execution path by construction | Real cloud provider behind `Provider` (O-1) + D-Bus |
| Execution gateway (Phase 3) | Tested (decision core) | `intelligence/gateway` (eclipse-gate): fail-closed parsing, derived L0–L3 incl. credential/boot-path escalation, deny-by-default egress allowlist, single-use expiring tickets, durable hash-chained audit (JSONL sink; tampered log refuses to open; verify binary `eclipse-audit-verify`); 36 tests green. D-Bus surface + privileged executor pending | Wire D-Bus under WSL when hardware unblocked |
| Compatibility: Wine/Proton | Not started | Phase 5, secondary | — |
| Compatibility: Waydroid | Not started | Phase 5, optional | — |
| ECLIPSE Collective | Not started | extension points only; no implementation in v1 | — |

## Open decisions

| ID | Decision | Recommendation | Blocking? |
|---|---|---|---|
| O-1 | Cloud AI provider/budget | BYO key, provider-agnostic | Phase 3 only |
| O-2 | Project license | GPL-3.0-or-later OS / Apache-2.0 SDK | Public distribution |
| O-3 | 32-bit edition scope | Frozen bookworm i386, EOL ~2028 | Phase 5 scope |
| O-4 | 2 GB test hardware | Real 2 GB machine or VM proxy | "Validated" claims |

## Immediate actions

1. Owner: run `docs/development-environment.md` steps 1–5 (VT-x, disk, WSL2, VM tooling).
2. Eng: `scripts/check-host.sh` until all PASS.
3. Eng: E2 — build `images/probe-amd64.yaml` (debos) and boot it in VirtualBox at
   2048 MB; record boot time / idle RAM in `docs/testing/reports/`.
4. Eng: E3 — Rust gateway decision core done (`intelligence/gateway`, 18 tests); next:
   D-Bus hello-world for intelligenced/gate once WSL is usable.

## Change log

- 2026-12-09 — D-Bus interfaces specified (session bus, per-user):
  `org.eclipse.Gate1` (Submit/Approve/Execute, ApprovalRequested signal,
  JSON payloads, typed error names, tickets never reach the model) and
  `org.eclipse.Intelligenced1` (Turn only; no approval/execute methods).
  Files: `intelligence/dbus/*.xml`; zbus server implementation pending Linux.
- 2026-12-09 — Durable audit: JSONL `AuditSink` with per-entry flush+sync;
  gateway refuses to act if the log cannot be written (`GateError::Audit`,
  fail-closed) and refuses to start on a tampered/broken log
  (`AuditLog::open_jsonl` verifies the chain). Ops binary
  `eclipse-audit-verify <file>` exits 0/1/2. Chain continues across restarts;
  tampering a recorded risk class is detected. 36/36 tests, clippy clean.
- 2026-12-09 — Intelligenced session skeleton: `intelligence/daemon`
  (eclipse-intelligenced) with provider trait, scripted provider and a strict
  model wire protocol (`{message, proposals}`, ≤4 proposals, 64 KiB cap, fenced
  JSON accepted). Proposals go only to eclipse-gate; the session has no execute
  method. 9 tests incl. garbage reply fails closed with zero gate entries.
  Workspace: 31/31 tests, clippy `-D warnings` clean.
- 2026-12-09 — Gateway security pass per ADR-0004/threat model: reads of
  credentials/keyrings/boot config now L2; writes/moves/deletes there L3
  (`~/.ssh`, `~/.gnupg`, keyrings, `/etc/shadow`, `/etc/polkit-1`, `/boot`, ...);
  `net.fetch` deny-by-default with exact/`*.suffix` egress allowlist, rejecting
  userinfo and lookalike hosts. 22/22 tests green.
- 2026-12-09 — E2 image definition authored: `images/probe-amd64.yaml` (debos):
  Debian 13 trixie minbase, GPT + bios_grub, btrfs root, GRUB legacy-BIOS,
  zram-generator at 25% with zstd, serial + tty autologin probe overlay.
  Build requires Linux with KVM; execution deferred with the WSL unblock.
- 2026-12-09 — Execution gateway decision core implemented: `intelligence/gateway`
  (crate `eclipse-gate`), Rust 1.100.1. Fail-closed proposal parsing (strict args,
  no relative/`..` paths), risk derived from action+args with model hints ignored,
  L2/L3 single-use expiring approval tickets, SHA-256 hash-chained audit with
  tamper detection. Schema extended to pin `fs.move`, `app.remove`,
  `service.restart`, `net.fetch`. 18/18 tests green (`cargo test`).
- 2026-12-09 — Desktop shell web prototype implemented in `desktop/shell/prototype/`
  (home, windows, terminal/files/settings/assistant/monitor/calculator/store/power,
  L2 approval demo); verified via headless captures + live interaction smoke test
  (open/close/search). Design validation only — not the QML production shell.
  Runbook: `docs/demo-runbook.md`.
- 2026-12-09 — Storage blocker resolved: D: has 163 GB free; repo/artifacts relocate to
  `D:\ECLIPSE` (junction at old path); checker now gates on the VM volume.
- 2026-12-09 — Phase 0 complete: assessment, 5 ADRs, architecture, dependency map,
  risk register, threat model, test strategy, repo skeleton, host checker.
