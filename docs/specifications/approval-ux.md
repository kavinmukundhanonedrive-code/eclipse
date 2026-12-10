# Approval UX contract — Gate1 ↔ desktop shell

Status: draft for the QML shell port · Applies to: `org.eclipse.Gate1`
D-Bus surface, approval sheet in the ECLIPSE shell · Date: 2026-12-10

The gate is fail-closed and the model never executes. The approval sheet is
the **only** component that calls `Approve`, and therefore the only place
where consent can ever be given. Everything below exists to keep that true.

## Consent enforcement (bus level, implemented 2026-12-10)

The shell must call `RegisterApprovalBroker()` once at startup; the first
caller wins and later registrations from other connections get
`Denied("an approval broker is already registered")`.

- `ApprovalRequested` is emitted as a **directed signal** to the broker's
  connection only; other clients never see the `approval_id` on the wire.
- `Approve` verifies the caller's unique bus name (authenticated by the bus
  daemon, not forgeable) against the registered broker; anyone else gets
  `Denied("only the registered approval broker may approve")`, and with no
  broker registered every `Approve` is denied.
- Residual risk (accepted until polkit): a same-user process that registers
  *before* the shell starts would be the broker. In the shipped image the
  shell is the session's first client; L3 still requires polkit re-auth, and
  `Execute` remains unwired. Revisit when the shell ships.

## Flow

```
Turn ──► Session ──► Gate.Submit ──► Submission (L2/L3: approval_id)
                                 └─ directed signal ApprovalRequested(id, risk, expires_at_ms)
Shell (registered broker) ◄──────────────────────┘
Shell (user) ──► Gate.Approve(id) ──► Ticket (single-use, expiring)
Shell ──► Eclipse executor (privileged, not built yet) ──► Execute(ticket)
```

The shell learns of pending approvals **only** through the signal; it does
not poll and does not parse model output to decide something needs approval.
`risk` and `decision` always come from the gate's derivation, never from the
model's `risk_hint`.

## The sheet

One sheet per approval, created from the signal plus the matching
`Submission` (the shell submitted it, so it has the JSON).

Contents, top to bottom:

1. **Risk badge** — `L2` (consequential) or `L3` (privileged/system). Colour
   and wording come from the gate's string; the shell adds no interpretation.
2. **Action line** — the *gate-canonicalised* action and arguments
   (`fs.delete`, target path). Rendered from the submission JSON, never from
   free model text.
3. **Intent** — the model's `intent` string, quoted, visually marked as
   "model's words, unverified". This is context, not a claim of truth.
4. **Consequences** — static text from the shell's action catalogue. Until
   rollback exists, L2 shows "no automatic undo"; L3 shows "changes system
   state; affects all users".
5. **Expiry** — countdown from `expires_at_ms`. At zero the sheet switches to
   *Expired*, disables both buttons, and closes itself; the gate would reject
   a late Approve with `org.eclipse.Gate1.Error.Expired` regardless.
6. **Buttons** — `Approve` and `Deny`. **Neither is focused by default**;
   Enter/Space do nothing until a button is deliberately focused. No
   auto-approve path exists at any layer.

L3 additionally inserts an identity step (re-auth) before `Approve` becomes
available; the mechanism (polkit agent vs. shell-native) is an open decision
for Phase 2.

## Denial

Closing the sheet or pressing `Deny` means "do not approve": the shell calls
nothing, the approval simply expires in the gate. This is deliberate — the
gate mints nothing on denial. Accepted gap: denials are not audited because
the gate never sees them; if that changes, add `Deny(id)` to Gate1 in a
versioned bump (V2), not silently.

## Ticket handling

- The ticket is used by the privileged executor only (not yet implemented);
  until then `Execute` fails closed with `Denied` and the sheet's success
  panel must say "approved, but no executor is installed" — never pretend
  the action ran.
- The token lives in memory only: never persisted, never logged, never sent
  over the model channel, never placed in chat history. Zeroise on drop in
  the Rust port.
- A ticket is presented with its `action` for display; if they disagree with
  the sheet's action, the shell shows the ticket's action and refuses to
  proceed (defence in depth; the gate's own hash chain is authoritative).

## Failure modes (all fail closed)

| Condition | Sheet behaviour |
|---|---|
| Gate name unreachable on the bus | No sheet; notice "gate unavailable — actions disabled" |
| `Submit` returns `Audit` error | Notice "blocked: audit log unavailable; nothing will run" |
| Signal arrives but submission JSON is missing/corrupt | Deny silently, log locally; never call Approve |
| `Approve` returns `Expired` | Sheet shows *Expired*; no retry, no nag |
| `Approve` returns `Denied` | Sheet shows *Denied*; offer "Ask again" which starts a new Turn |
| Duplicate signal for the same id | One sheet; idempotent by `approval_id` |

## Non-goals

- No approval batching, no "approve for this session", no persistent grants.
- No model-generated button labels or risk wording anywhere in the sheet.
- No auto-focus, auto-approve, or countdown-triggered approval.
- No ticket in clipboard, notifications, screenshots of history, or bug
  reports (redact any `token` field on export).

## Test hooks (for the QML port)

- Signal-only discovery: kill the gate process mid-session; the shell must
  show "gate unavailable" and offer no approve control.
- Two rapid L2 submissions: two sheets, independent ids and countdowns.
- Approve after expiry (clock skew by 1 s): shows *Expired*, gate returns
  `Expired`, nothing executes.
- Assert the shell never emits `Approve` without a prior `ApprovalRequested`
  for that id (log assertion in the port's integration test).
