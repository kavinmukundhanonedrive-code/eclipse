# ADR-0004: Execution Gateway — Fail-Closed, Risk-Classed, Independent of the Model

- **Status:** Accepted (Phase 0)
- **Date:** 2026-12-09

## Context

The directive's central safety requirement: the model must never have unrestricted
authority; consequential operations require explicit approval; the gateway enforces
boundaries *independently of the model*, including when the model claims an action is
safe. Prompt injection, malicious documents/pages, and untrusted tool output must not
be able to escalate.

## Decision

**`eclipse-gate`** is a per-user Rust broker and the *only* path by which AI-initiated
mutations occur.

Pipeline: `validate → classify → approve? → execute → audit → verify → rollback (if
needed)`.

1. **Schema-first actions.** Only enumerated action types exist
   (`file.write/delete/move`, `app.install/remove`, `settings.set`, `service.restart`,
   `net.call`, `shell.exec` with restricted profile). Unknown fields/actions are
   rejected. `shell.exec` is capability-gated and L2+ by default, disabled for
   autonomous mode.
2. **Risk classification is derived, not trusted.** Class computed from action type +
   validated arguments (paths: user-scope vs system; targets: security services, keyring,
   boot config → L3). Model's `risk_hint` is advisory only.
3. **Approval:** L0/L1 auto with audit + undo record; L2 → Approvals1 desktop dialog
   (explicit, human); L3 → polkit authentication + typed confirmation phrase. Approvals
   are never rendered inside model chat.
4. **Execution:** through constrained backends — PackageKit (apt/Flatpak), atomic file
   broker (O_TMPFILE + rename, path allowlist, no symlink traversal), systemd D-Bus,
   NM D-Bus. No free-form command assembly. Secrets are refused by policy at every layer.
5. **Audit:** append-only, hash-chained log via `eclipse-auditd` (action, args digest,
   risk, decision, principal, result, rollback ref). Verification tool detects chain
   breaks.
6. **Fail-closed:** if the gateway is down, nothing executes. Tickets are single-use,
   short-TTL, action-bound, and cannot be replayed with altered args (digest-bound).
7. **Rollback:** snapshot refs pre-execution for L1+ file/config ops; btrfs snapshot for
   system config; undo records expire per policy.
8. **Threat model:** all external content (documents, web, tool output) is untrusted;
   the planner strips instructions from data (content is data, never commands); output
   is re-validated post-tool.

## Consequences

- Positive: a compromised or manipulated model can still only *propose*; safety does not
  depend on model alignment; audit supports accountability and debugging.
- Negative: approval UX friction; more engineering than "run this shell string".
- Mitigation: smart defaults (L0/L1 frictionless), approval batching for workflow steps,
  clear intent summaries (sanitized, rendered as text).

## Rejected alternatives

- **Sandboxed root agent with allowlist:** still one exploit away from total authority.
- **Prompt-based safety only:** categorically insufficient (injection).
- **Running AI as root:** violates least privilege; rejected outright.
