# ECLIPSE OS — System Architecture (Component Level)

Version: 0.1 (Phase 0) · Status: proposed · Companion to `phase-0-assessment.md`

---

## 1. Layer model

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ L5  User surfaces            shell · launcher · panel · settings · files   │
│                              notifications · lock · terminal · assistant UI │
├─────────────────────────────────────────────────────────────────────────────┤
│ L4  Intelligence             intelligenced · router · context · planner     │
│                              model runners (llama.cpp) · cloud adapters     │
├─────────────────────────────────────────────────────────────────────────────┤
│ L4s Execution gateway        eclipse-gate: validate→classify→approve→       │
│                              execute→audit→verify→rollback                  │
├─────────────────────────────────────────────────────────────────────────────┤
│ L3  Session/desktop infra    KWin (Wayland) · portals · PipeWire/WP ·       │
│                              NetworkManager · power-profiles-daemon · hwd   │
├─────────────────────────────────────────────────────────────────────────────┤
│ L2  Core system services     systemd · journald · udev · polkit ·          │
│                              PackageKit · D-Bus · oomd · timesyncd · homed  │
├─────────────────────────────────────────────────────────────────────────────┤
│ L1  Kernel + hardware        Debian 6.12 LTS · drivers · firmware · btrfs   │
└─────────────────────────────────────────────────────────────────────────────┘
```

Strict rule: arrows of *authority* point downward only through `eclipse-gate` (for
mutations) and through polkit (for privilege). Telemetry/event streams may flow upward
(journald exports, D-Bus signals, udev events) after redaction.

## 2. Process inventory (target)

| Process | Scope | Privilege | Language | Responsibility |
|---|---|---|---|---|
| `eclipse-session` | user | unprivileged | Rust | session target: dbus session, env, portals wiring |
| `kwin_wayland` | user | unprivileged | C++/Qt | compositor + WM (reused) |
| `eclipse-shell` | user | unprivileged | C++/QML | panel, overview, launcher host |
| `eclipse-notifications` | user | unprivileged | C++/QML | notification center daemon |
| `eclipse-settings` | user | unprivileged | C++/QML | settings app (thin over D-Bus) |
| `eclipse-files` | user | unprivileged | C++/QML | file manager |
| `eclipse-hwd` | system | dedicated user, no root | Rust | hardware profile detect/apply |
| `eclipse-intelligenced` | user | unprivileged | Rust | context, routing, planning, tools |
| `llama-server` (child) | user | unprivileged, cgroup-capped | C++ | local inference (llama.cpp) |
| `eclipse-gate` | user | unprivileged broker; privilege via polkit | Rust | execution gateway, audit |
| `eclipse-secrets` | user | unprivileged | Rust | keyring service (later phase) |
| `eclipse-auditd` | system | dedicated user | Rust | append-only, hash-chained audit log |

No AI-related process runs as root. `eclipse-hwd` and `eclipse-auditd` use dedicated
unprivileged system users with narrow D-Bus policies.

## 3. Interfaces (control plane)

D-Bus names are versioned; JSON payloads use JSON Schema (checked into
`docs/specifications/`).

| Interface | Bus | Methods (excerpt) | Notes |
|---|---|---|---|
| `org.eclipse.Hardware1` | system | `GetProfile`, `GetCapabilities`, `ApplyProfile` | applied via udev/sysfs/drop-ins; polkit for changes |
| `org.eclipse.Intelligence1` | session | `Ask(stream)`, `Cancel`, `GetStatus` | token stream over Unix socket fd |
| `org.eclipse.Gate1` | session | `Propose(action) → ticket`, `Approve(ticket)`, `Deny`, `Status` | the only mutation path for AI |
| `org.eclipse.Approvals1` | session | signals `ApprovalRequested` | consumed by shell UI |
| `org.eclipse.Audit1` | system | `Query`, `Verify` | read-only; log written by auditd |
| `org.eclipse.Settings1` | session+system | typed namespaces | settings app backend |

**ActionProposal schema (v1, excerpt):**

```json
{
  "id": "uuid",
  "action": "file.write | file.delete | app.install | settings.set | service.restart | shell.exec | net.call",
  "args": { "...": "validated per action type" },
  "intent": "human-readable rationale (untrusted prose, never executed)",
  "risk_hint": "model's guess — advisory only, gateway decides"
}
```

The gateway ignores `risk_hint` for enforcement; risk class is derived from the action
type + validated arguments + path/target analysis.

## 4. Risk classes and enforcement

| Class | Examples | Policy |
|---|---|---|
| L0 | read stats, list allowed dirs, query settings | auto, audited |
| L1 | create/rename within user scope, reversible settings | auto, audited, undo record |
| L2 | permanent delete, app install (user), network profile change | **explicit UI approval** (Approvals1) |
| L3 | system config, permissions, services, security/network daemons, destructive ops | polkit auth + typed confirmation + audit |

Enforcement is implemented in `eclipse-gate` only. The desktop UI renders approval
dialogs from `Approvals1`; the model never renders or intercepts approvals.

## 5. Event/telemetry streams (upward)

- journald → `intelligenced` (filtered, redacted; rate-limited)
- udev events → hwd → profile changes → settings/shell
- KWin window events → shell (via Wayland protocols/extensions)
- cgroup/PSI stats → oomd + shell monitor widget
- All model-visible system context is produced by a **context builder** with an explicit
  allowlist (no env dumps, no keyring, no full home walks).

## 6. Failure boundaries

| Failure | Containment | Recovery |
|---|---|---|
| Model crash / OOM | user service + cgroup caps | systemd restarts with backoff; desktop unaffected |
| `intelligenced` wedge | systemd user unit timeout | restart; session intact |
| Gateway crash | no mutation possible while down (fail-closed) | restart; tickets expire |
| Compositor crash | separate process; session target | auto-restart to login/lock (Phase 2: crash-to-lock) |
| Update failure | btrfs snapshot + boot counting | auto-rollback to last good snapshot |
| Audit log tamper | hash chain + dedicated user + restricted perms | verification tool reports break at seq N |

## 7. Storage layout (btrfs)

```
@            /            ro base + overlays (image updates later: @root_a/@root_b)
@home        /home        user data (snapshots on demand, not per-boot)
@var         /var         logs, PackageKit cache (snapshot policy: daily)
@snapshots   /.snapshots  pre/post update + pre-L2/L3 mutation records
swapfile     /swap       zram first tier, disk second tier
```

Retention: keep last 5 root snapshots + 7 daily @var snapshots; prune size-capped.

## 8. Boot flow

1. Firmware → sd-boot (UEFI, UKI) or GRUB (BIOS) → kernel + initrd.
2. `systemd` → `eclipse-hwd` (detect profile, set zram/sysctls) → NM, PipeWire, polkit.
3. `getty`/display-manager → user session target.
4. `eclipse-session` → dbus session → KWin → shell.
5. `eclipse-intelligenced` started on demand (first AI use or autostart pref), never
   before session is interactive (boot-time AI is forbidden by design).

## 9. Explicit non-goals (Phase 1–3)

- No custom kernel patches.
- No root AI daemon.
- No remote execution (Collective = extension points only).
- No X11 session.
- No automatic cloud upload of files; cloud calls carry explicit, minimal payloads.
