# ECLIPSE OS — Project Status

Last updated: 2026-12-10 · Phase: **3 — Intelligence & execution (D-Bus surface green in CI)**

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
| Dev environment readiness | **Blocked (local VMs only)** | VT-x firmware off; no WSL/VM tooling. CI track added: image builds and 2048 MB boot tests on stock GitHub runners, no KVM. Storage resolved: D: has 163 GB free → artifacts on `D:\ECLIPSE` | Optional BIOS unblock for local VMs |
| Host readiness checker | Implemented | `scripts/check-host.sh` | Run after optional local setup |
| Bootable amd64 image (Phase 1) | Tested (CI boot smoke) | Live ISO builds and boots to a root shell in CI (`images/scripts/build-live-iso.sh`; `images.yml` ISO job + QEMU TCG smoke at 2048 MB). Probe overlay: zram 25% zstd, tty+serial root autologin. Run 6 captures idle metrics over serial: **182 MiB used, 1788 available, zram 492 MiB idle, 54.9 s TCG boot**. Baseline: `docs/testing/reports/2026-12-10-probe-2048mb-ci.md`. debos recipe `probe-amd64.yaml` retained for the release disk image | Native F9 USB baseline (owner, optional) |
| Legacy 32-bit edition (Phase 5) | Under research | bookworm i386 frozen-stack policy | Phase 5 planning |
| Desktop shell MVP (Phase 2) | Not started | blocked by Phase 1 gate | — |
| Approval UX contract | Designed + bus consent enforced | `docs/specifications/approval-ux.md`: signal-only discovery, gate-derived risk/action, no default focus, countdown expiry, ticket never persisted/logged, fail-closed failure matrix. Consent enforcement implemented 2026-12-10: single `RegisterApprovalBroker`, `ApprovalRequested` directed to the broker only, `Approve` checks the caller's bus-authenticated unique name, no broker → all approvals denied (2 new bus tests) | QML approval sheet in the port |
| Desktop shell prototype (web) | Implemented · visual-tested | Design validation + interaction spec for the QML port; scripted stub AI, simulated metrics. See `docs/demo-runbook.md` | Port to Qt6/QML after Phase 1 |
| Intelligence core (Phase 3) | Tested (session + provider + D-Bus) | `intelligence/daemon` (eclipse-intelligenced): strict model wire protocol (1 turn object, ≤4 proposals, fenced or bare JSON), provider trait + scripted provider, OpenAI-compatible HTTP provider (BYO key, 64 KiB response cap, no key in errors) with offline stub tests. `intelligence/ipc` serves `org.eclipse.Intelligenced1.Turn` on the session bus (zbus 5), typed `org.eclipse.Intelligenced1.Error.{Provider,Protocol,Gate}`; proposals handed to eclipse-gate; no execution path by construction. Bus tested against a private dbus-daemon in CI | Local inference backend (llama.cpp) decision |
| Execution gateway (Phase 3) | Tested (decision core + D-Bus) | `intelligence/gateway` (eclipse-gate): fail-closed parsing, derived L0–L3 incl. credential/boot-path escalation, deny-by-default egress allowlist, single-use expiring tickets, durable hash-chained audit (JSONL sink; tampered log refuses to open; verify binary `eclipse-audit-verify`). `intelligence/ipc` serves `org.eclipse.Gate1` (Submit/Approve/Execute, typed errors); approvals require a registered broker (directed signal + caller identity check); `Execute` fails closed with `Denied` until the approval sheet owns consent. Bus tested in CI against a private dbus-daemon; 69 workspace tests | Privileged executor wiring after the approval sheet |
| Privileged executor (Phase 3) | Tested (file + package backends) | `intelligence/executor` (eclipse-executor) per ADR-0006: `consume_plan → Backend::run → record_execution_for`; consumption precedes dispatch, failures recorded and never retried. `FileBackend`: atomic writes (temp+rename, sha256 digest), permanent file deletes, moves — user root only, symlinks refused anywhere in the path, directory deletes refused, trash mode refused until implemented; 13 tests (L2 delete end-to-end, L3 outside-root refusal, symlink escape). `PkgBackend`: apt install/remove via PackageKit (CreateTransaction → Resolve → Install/RemovePackages, waits for `Finished`; polkit prompt comes from PackageKit itself), Flatpak refused until implemented; tested against a mock PackageKit service on a private dbus-daemon, incl. L2 approve→ticket→mock-install end-to-end. `Execute` stays `Denied` until the approval sheet owns Approve | Approval sheet, then wire Execute |
| Compatibility: Wine/Proton | Not started | Phase 5, secondary | — |
| Compatibility: Waydroid | Not started | Phase 5, optional | — |
| ECLIPSE Collective | Not started | extension points only; no implementation in v1 | — |

## Memory budget (acceptance, binding)

- **The whole OS must run inside 1 GB** on the 2 GB machine — shell, session
  services, intelligence daemon, zram working set, all of it. The other
  ~1 GB is the user's.
- Measured so far: probe base OS at idle = **182 MiB** (CI run 6). The shell
  and session stack still have ~840 MiB of headroom to fit in.
- Every Phase 2/3 acceptance bench reports `free -m` at idle and under a
  representative session; a regression above the 1 GB reserve blocks the
  milestone.

## Open decisions

| ID | Decision | Recommendation | Blocking? |
|---|---|---|---|
| O-1 | Cloud AI provider/budget | BYO key, provider-agnostic | Phase 3 only |
| O-2 | Project license | GPL-3.0-or-later OS / Apache-2.0 SDK | Public distribution |
| O-3 | 32-bit edition scope | Frozen bookworm i386, EOL ~2028 | Phase 5 scope |
| O-4 | 2 GB test hardware | Real 2 GB machine or VM proxy | "Validated" claims |
| O-5 | Executor privilege model | Polkit-delegated backends from the session daemon, no root agent (ADR-0006) | Execute wiring |

## Immediate actions

1. Eng: approval sheet in the QML shell per `docs/specifications/approval-ux.md`
   (signal-only discovery, no default focus, expiry countdown, fail-closed
   failure matrix).
2. Owner (optional): F9-boot the ISO from USB on the 2 GB machine for a native
   baseline; the BIOS/VT-x unblock is only needed for local VMs.
3. Eng: after the approval sheet lands, wire `Gate1.Execute` to
   `eclipse-executor` (file broker first), then build the PackageKit and
   systemd backends.

## Change log

- 2026-12-10 — PackageKit backend (`PkgBackend`, ADR-0006): apt install and
  remove via `CreateTransaction → Resolve → InstallPackages/RemovePackages`,
  waiting for `Finished`; non-success exit codes are backend errors; Flatpak
  is refused until implemented. Polkit authorisation is PackageKit's own, so
  re-auth happens in the desktop's agent later. Tested against a mock
  PackageKit service on a private dbus-daemon (resolve/install/remove,
  not-found, failed transaction, flatpak refusal, L2 end-to-end); the
  blocking calls are to run on a dedicated thread once `Execute` is wired.
  7 new tests (76 workspace total).
- 2026-12-10 — CI logs are public: every run force-pushes `test.log`,
  `clippy.log` and `run.txt` to the `ci-logs` branch (anonymous diagnosis;
  job logs stay auth-gated). Fixed the Linux-only `ptr_arg` clippy failure
  (`gate_with_home(&Path)` — `cfg(unix)` code is invisible to Windows lint);
  CI green on `2fcc30c`, 67 tests.
- 2026-12-10 — Approval consent enforced at the bus (ADR-0006 point 8, bus
  increment): `Gate1.RegisterApprovalBroker` (first caller wins),
  `ApprovalRequested` emitted as a directed signal to the broker only, and
  `Approve` verifies the caller's bus-authenticated unique name — no broker
  or a different caller → `Denied`. Residual first-registrant risk accepted
  until the shell ships first and L3 polkit re-auth lands. 2 new wire tests
  (69 workspace total).
- 2026-12-10 — File broker backend (ADR-0006): atomic writes (temp + rename,
  sha256 outcome digest), permanent single-file deletes, moves. Refusals:
  anything outside the user root (all L3 paths), symlinks in any path
  component, directory deletes, trash mode (not implemented), bad base64.
  End-to-end: L2 delete ticket executes once with `ticket.consumed` +
  `action.executed` in the chain; an L3 ticket for an outside-root file is
  refused by the backend. Decision recorded: `Execute` wiring waits for the
  approval sheet (today any session client could call `Approve` — the
  consent UI is the prerequisite). Executor 13 tests; workspace 62, clippy
  clean.

- 2026-12-10 — `eclipse-executor` skeleton (ADR-0006): ticket consumption is
  the first act, args come only from `consume_plan`, a failed backend is
  audited as `failed:` and never retried, and an unknown ticket never reaches
  the backend. 4 tests with a recording backend; clippy clean. `Execute`
  remains `Denied` until a real backend exists.

- 2026-12-10 — Gate retains canonical args beside each ticket
  (`Gate::consume_plan → ExecutionPlan`), so the future executor never
  re-parses model output; plain `consume` still works and drops the plan.
  Expired/reused tickets clean up both maps. 19 gateway tests.

- 2026-12-10 — ADR-0006 drafted: privileged execution via polkit-delegated
  backends from the session daemon (no root agent, no setuid). Gate retains
  canonical args beside the ticket (`consume → ExecutionPlan`); executor is a
  library with a total dispatch table over the ten actions; any action with
  no installed backend fails closed. `Execute` stays `Denied` until the first
  real backend (file broker) is natively tested. Owner decision O-5.

- 2026-12-10 — Approval UX contract drafted (`docs/specifications/approval-ux.md`):
  signal-only discovery of pending approvals, gate-derived action/risk on the
  sheet, model intent quoted as unverified, no default focus, countdown
  expiry, denial = non-approval (no bus call), ticket memory-only/never
  logged, and a fail-closed failure matrix. L3 re-auth mechanism left open.
- 2026-12-10 — D-Bus surface green in CI (`e7bc532`): `CI` job installs
  `dbus` and runs the four bus tests against a private `dbus-daemon` (submit→
  approve→signal round trip, typed `Denied` on Execute, Turn through the
  gate, Version property). Workspace now 49 tests, clippy `-D warnings` clean.

- 2026-12-10 — Idle metrics captured in the CI boot smoke (run 6, `b19c9b2`):
  182 MiB used of 1971 MiB, 1788 available, zram 492.8M zstd idle at priority
  100, 54.9 s kernel+userspace under QEMU TCG. Smoke now drives
  `systemd-analyze`/`free -m`/`zramctl` over the serial console via a FIFO
  before `poweroff`. Folded into the 2048 MB baseline report.
- 2026-12-10 — D-Bus surface implemented (`intelligence/ipc`, zbus 5 pinned:
  6.x dropped the blocking client used by the tests). `eclipse-sessiond`
  serves `org.eclipse.Gate1` and `org.eclipse.Intelligenced1` on the session
  bus from one shared agent (one audit chain); typed errors per the XML
  (`org.eclipse.*.Error.*`), `ApprovalRequested` emitted on L2/L3 Submit,
  `Execute` fails closed with `Denied` until a privileged executor exists.
  `AuditSink` gained a `Send` bound so the gate can live behind a Mutex.
  4 bus tests against a private dbus-daemon + 8 agent tests; CI installs
  `dbus` for the Rust job. Workspace: 49 tests locally (bus tests skip on
  Windows), clippy clean.

- 2026-12-10 — Probe live ISO boots green in CI: run 5 reaches root autologin
  at 2048 MB under QEMU TCG (`-cpu max`, multithreaded TCG, virtio-rng) in a
  ~216 MiB hybrid ISO; zram swap (504 MiB) active, multi-user in ~53 s
  emulated. Fixes along the way: lazy unmount in the build trap (a failing
  EXIT trap had masked the real result), ISO upload on failure, x86-64-v2 CPU
  for the smoke, and keeping `dev/proc/sys/run` as empty dirs in the squashfs
  (excluding them panicked init). CI job and boot logs are published to the
  `ci-iso-logs` / `ci-smoke-logs` branches for anonymous access. Baseline:
  `docs/testing/reports/2026-12-10-probe-2048mb-ci.md`.
- 2026-12-10 — Intelligence gets a real model transport: `OpenAiCompatProvider`
  (any OpenAI-compatible chat-completions endpoint, BYO key per O-1) behind the
  `Provider` trait. 64 KiB capped responses, HTTP errors mapped without leaking
  the key, `{}`/empty content rejected. 5 tests run against an in-process stub
  server — no network needed. Workspace: 50/50 tests, clippy `-D warnings` clean.
- 2026-12-10 — CI build track: the probe is now built as a live ISO without
  KVM (`images/scripts/build-live-iso.sh`: mmdebstrap trixie → live-boot
  initramfs → zstd squashfs → grub-mkrescue hybrid ISO) and boot-smoke-tested
  in QEMU TCG at 2048 MB. Workflows: `ci.yml` (Rust tests + clippy) and
  `images.yml` (ISO build + boot smoke, artifacts). Removes WSL/VT-x from
  image bring-up; the debos recipe stays for release disk images.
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
