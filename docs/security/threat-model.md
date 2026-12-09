# ECLIPSE OS — Security Threat Model (v0.1)

Scope: Phase 0–3 surface. Review at each phase gate and before any public release.

## 1. Assets

- User files and credentials (keyring, SSH keys, tokens).
- System integrity: boot chain, packages, system configuration.
- AI provider API keys and billing.
- Audit trail integrity.
- User privacy: conversation content, screen context, telemetry.

## 2. Trust boundaries

TB1: external content (web pages, documents, tool output) → intelligence layer.
TB2: intelligence layer (untrusted reasoning) → gateway (mutation authority).
TB3: unprivileged user services → privileged system operations (polkit).
TB4: sandboxed apps (Flatpak) → user data.
TB5: device (local) → cloud provider.
TB6: update channel (network) → bootable system image.

## 3. Threats and controls

| Threat | STRIDE | Control |
|---|---|---|
| Prompt injection via document/web/tool output causing harmful action | Spoofing/Tampering | Content treated as data; planner instruction isolation; gateway derives risk class independently; L2/L3 human approval; adversarial suite |
| Model "claims safe" to bypass checks | Elevation | Gateway ignores model risk hints; schema-only actions; capability allowlist |
| Secret exfiltration through model context or logs | Info disclosure | Secrets via eclipse-secrets; context allowlist; redaction; egress allowlist per provider; no env dumps |
| Malicious GGUF / model registry poisoning | Tampering | SHA-256 allowlist; signed registry; no auto-download |
| Tool output (e.g., file contents) instructs the model | Tampering | Output sanitizer; data/instruction separation; post-tool re-validation |
| Privilege escalation via gateway backends | Elevation | Constrained brokers (PackageKit/systemd D-Bus); path allowlist; no command strings; polkit on every L3 |
| Replay/alteration of approved tickets | Tampering | Single-use, TTL, arg-digest-bound tickets; audit chain |
| Sandbox escape via third-party app | Elevation | Flatpak sandbox + AppArmor + userns policy; no host device passthrough by default |
| Evil-maid / boot tampering | Tampering | Optional Secure Boot with MOK; dm-verity for atomic images (Phase 1.5); measured boot later |
| Update channel compromise | Tampering | Signed images/repo; rollback protection (boot counting + version floor) |
| DoS via AI resource exhaustion | DoS | cgroup caps, oomd, PSI-aware unloading; AI cannot starve session |
| Audit tampering | Repudiation | Hash-chained append-only log; dedicated user; verification tool |
| Network interception of cloud calls | Info disclosure | TLS pinning per provider domain (configurable), certificate validation on by default |

## 4. AI-specific invariants (non-negotiable)

1. No model output is executed; only validated ActionProposals are.
2. No AI process holds root; privilege exists only via polkit at gate execution.
3. Approvals are rendered by trusted desktop UI, never by the model.
4. External content never enters the planner's instruction channel.
5. Secrets never enter model context; requests are minimized and user-visible.
6. Every L1+ action is auditable and (where feasible) reversible.
7. Offline operation never degrades security posture (no fallback to less-safe paths).

## 5. Out of scope for v1

- Hardware attacks (DMA, cold boot), supply-chain verification of all upstreams,
  multi-tenant remote execution (Collective), anti-forensics resistance.

## 6. Test evidence required (Phase 3 gate)

- Injection corpus (≥100 cases) run against gateway with zero unauthorized executions.
- Ticket replay/alteration tests.
- Egress allowlist verification (tcpdump-based).
- Approval UI spoofing tests (no model-rendered dialogs).
- Crash containment: kill -9 each AI service, session survives.
