# ADR-0003: Intelligence Runtime — Rust Daemon + llama.cpp + Provider-Agnostic Cloud

- **Status:** Accepted (Phase 0)
- **Date:** 2026-12-09

## Context

Requirements: model-agnostic interface, local + cloud backends, routing by
complexity/hardware/network/privacy/cost, streaming, structured tool calls, per-user
isolation, offline operation, 2 GB viability, zero software budget.

## Decision

1. **`eclipse-intelligenced`** — per-user systemd user service, Rust/tokio. Owns: context
   manager (allowlisted system context), intent interpretation, planner, tool selection,
   provider routing, streaming protocol, cancellation. Exposes
   `org.eclipse.Intelligence1` (D-Bus control) + token stream over a Unix socket.
2. **Local runtime:** llama.cpp `llama-server` spawned as a cgroup-limited child, models
   GGUF Q4; model registry with capability metadata (params, RAM need, ctx len, tasks);
   load/unload policy driven by profile + idle timer + PSI memory pressure.
3. **Cloud adapter:** HTTP(S) clients behind one trait: OpenAI-compatible (primary),
   Anthropic-compatible (adapter), self-hosted endpoint (same OpenAI schema). BYO key,
   stored via `eclipse-secrets` (systemd-creds), never in model context, never in logs.
4. **Router:** deterministic policy engine (not a model) scoring candidates on task
   class, hardware profile, network state, privacy tag, cost ceiling, latency SLO.
   Offline-first: if offline, local-only with graceful capability degradation.
5. **Protocol:** all model output parsed as structured JSON against JSON Schema; free
   text is only rendered, never interpreted as instructions to the OS.
6. **Isolation:** user-scope only; seccomp + systemd hardening; NoNewPrivileges; PSI-aware
   caps; crash never affects PID 1 or session.

## Consequences

- Positive: small static binaries, memory safety at the trust edge, first-class
  cancellation (Rust async), no Python runtime overhead on 2 GB, no vendor lock-in.
- Negative: Rust + Qt shell means two language ecosystems; llama.cpp API churn; cloud
  provider schema drift.
- Mitigation: thin FFI-free design (llama.cpp accessed over localhost HTTP, not linked);
  contract tests per provider; schema versioning.

## Alternatives considered

- **Python orchestrator:** fastest to prototype, but ~60–120 MB interpreter overhead and
  GIL complexity for streaming; rejected for the shipped daemon (allowed for dev scripts).
- **Go:** viable; Rust chosen for tighter memory control and stronger type-level
  guarantees in the gateway-adjacent code.
- **Single bundled runtime (ollama):** convenient but opinionated, heavier, and harder
  to enforce per-model cgroup policy; llama.cpp server is leaner.

## Resource notes

Tiny model (≤1B Q4) 350–600 MB RSS; never autoloaded on Legacy profile; unload after
5 min idle (configurable). First-token targets: local tiny 0.3–1.5 s, cloud 0.8–3 s.
