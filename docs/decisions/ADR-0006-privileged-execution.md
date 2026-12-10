# ADR-0006: Privileged Execution — Polkit-Delegated Backends, No Root Agent

- **Status:** Proposed (Phase 3)
- **Date:** 2026-12-10
- **Relates to:** ADR-0004 (execution gateway), approval UX contract

## Context

`org.eclipse.Gate1.Execute` currently fails closed (`Denied`): the decision
core mints single-use, hash-bound, expiring tickets, but nothing turns a
consumed ticket into an actual system change. ADR-0004 already constrains
*what* may execute (PackageKit, atomic file broker, systemd D-Bus, NM D-Bus —
no free-form command assembly); it does not say *where the privilege lives*.

The gate is a per-user session-bus service. Most user-visible actions need
elevated rights somewhere: `app.install` needs root package management,
`service.restart` touches system units, `settings.set` may write system
config, and L3 actions touch boot/credentials territory.

Options considered:

1. **Root system daemon with signed tickets.** Session gate MACs tickets; a
   root daemon on the system bus verifies and executes. Needs a shared key
   lifecycle, a new privilege boundary, and its own attack surface.
2. **setuid helper.** Same privilege boundary as 1 with worse tooling and
   auditability; rejected immediately.
3. **Run the AI/gate as root.** Violates ADR-0004 outright; rejected.
4. **Polkit-delegated backends from the session daemon.** The executor runs
   unprivileged in the user session and calls well-defined D-Bus APIs whose
   privilege is granted per-operation by polkit (PackageKit, systemd,
   NetworkManager). No new privileged process exists.

## Decision

Adopt option 4. The privileged executor is a **library** (`eclipse-executor`)
inside the session daemon; privilege is borrowed per call from the system's
existing polkit-mediated APIs, never held.

1. **Execution plans stay gate-side.** The gate retains the validated,
   canonicalised arguments alongside the ticket, and `consume` yields an
   `ExecutionPlan { ticket, args }`. The ticket string crossing D-Bus remains
   the current six-field JSON; **args never travel in the ticket**, never
   reach the model, and never leave the gate except to the executor.
2. **One dispatch table.** `action → backend call`, total over the ten
   actions; any action without an installed backend is a hard fail-closed
   `Denied` ("no backend for …"), never a generic fallback.
3. **Backends are traits.** CI exercises the orchestration (consume → dispatch
   → record → report) against a recording backend; the Linux backends
   (PackageKit, systemd, NM, atomic file broker) land behind the same trait
   and are integration-tested on a real session, not in CI.
4. **Consumption is the first act.** No backend is touched before
   `gate.consume` succeeds and the `ticket.consumed` audit entry is durable.
   `ReusedTicket`/`Expired` abort with no side effects.
5. **Audit the outcome truthfully.** After dispatch the executor records
   `action.executed` or `action.failed` with an outcome digest. If recording
   fails after the action ran, report failure to the caller and never pretend
   the audit is intact; the log's chain-verification tool remains the source
   of truth.
6. **L3 re-auth doubles up.** For L3 the backend's polkit prompt is the
   re-authentication step the approval sheet promises; the gate's approval
   remains required regardless of polkit's cached authorisation.
7. **No retries on tickets.** A failed backend is reported; retrying is a new
   proposal → new approval → new ticket.
8. **Execute wiring is gated on consent enforcement, not just backends.**
   The first real backend (file broker) is implemented and CI-tested, but
   `org.eclipse.Gate1.Execute` stays `Denied` until the approval sheet owns
   `Approve`. Consent enforcement now exists at the bus level (2026-12-10):
   a single registered approval broker receives `ApprovalRequested` as a
   directed signal, `Approve` checks the caller's bus-authenticated unique
   name, and with no broker registered all approvals are denied. Residual
   risk (first-registrant wins) is accepted until the shell starts first in
   the session and L3 polkit re-auth lands. The consent *UI* (per the
   approval-UX contract) is still the prerequisite for wiring `Execute` to
   the executor; the recording backend is test scaffolding, never a product
   backend.

## Consequences

- Positive: no new privileged daemon; polkit policy is inspectable and
  testable with `pkcheck`; the privilege each action needs is exactly the
  privilege its backend call requests.
- Positive (2026-12-10): apt install/remove now has a real backend
  (`PkgBackend`, blocking PackageKit client tested against a mock service).
  It is blocking by design — when `Execute` is wired, the bus must run the
  executor on a dedicated thread and add a watchdog, since a silent
  PackageKit transaction would otherwise hang the caller.
- Negative: execution depends on freedesktop stacks (PackageKit, polkit)
  being present; distroless/minimal images must ship them or those actions
  are simply unavailable (fail-closed, acceptable).
- Negative: some actions (system file writes under `/etc` beyond package
  management) have no polkit-mediated API; they remain blocked until a
  purpose-built helper exists — that helper would require a new ADR.

## Open points

- File broker for system paths: systemd-tmpfiles? a small privileged helper?
  Out of scope until the user-path broker is green.
- Whether `Execute` moves to a dedicated `eclipse-execute1` interface once
  backends exist (keeps ticket verification and execution in one component).
