# ECLIPSE OS — Risk Register

Scoring: Likelihood (L) × Impact (I), 1–5. Review monthly.

| ID | Risk | L | I | Score | Mitigation | Owner | Status |
|---|---|---|---|---|---|---|---|
| R-01 | Native 32-bit desktop stack goes stale after Debian 12 LTS (2028) | 4 | 4 | 16 | Frozen-stack policy; own i386 archive; EOL announced ≥12 mo ahead; possible ECLIPSE-maintained backports | Arch | Open |
| R-02 | 2 GB profile cannot sustain local AI + browser | 4 | 3 | 12 | Cloud-first on Legacy; tiny models only, aggressive unload; documented limits; acceptance suite on real HW | Arch | Open |
| R-03 | Custom desktop scope outruns solo capacity | 4 | 4 | 16 | Reuse KWin; phased shell (panel→launcher→settings→files); strict MVP gates | Product | Open |
| R-04 | Gateway bypass via injection or tool output | 3 | 5 | 15 | Derive risk classes server-side; schema-only actions; approval outside chat; adversarial test suite in Phase 3 | Security | Open |
| R-05 | Kernel/GPU/firmware regressions on Skylake-era and older HW | 3 | 3 | 9 | Debian kernel (no patches); GPU matrix on HD 530 + one AMD/NVIDIA; software-render fallback | Arch | Open |
| R-06 | Dev host blockers (VT-x off, 24 GB free) stall Phase 1 | 5 | 3 | 15 | User setup runbook; external SSD recommended; check-host.sh gates | User+Eng | **Active** |
| R-07 | HDD-only build/test slowness burns iteration time | 4 | 2 | 8 | External USB SSD for VM; ccache/sccache; night builds | Eng | Open |
| R-08 | Ubuntu/Arch ecosystem expectations leak in (snap, AUR) | 2 | 2 | 4 | Foundation ADR is normative; packaging policy | Arch | Closed (policy) |
| R-09 | Cloud provider schema drift breaks routing | 3 | 3 | 9 | Provider contract tests; OpenAI-compatible core; adapters isolated | Eng | Open |
| R-10 | Dual-boot install damages existing Windows data | 2 | 5 | 10 | Calamares ESP-safe defaults; manual mode; backup guidance; VM-first testing | Eng | Open |
| R-11 | Secure Boot blocks boot on stock machines | 3 | 3 | 9 | Documented MOK enrollment; SB optional; unsigned fallback documented | Eng | Open |
| R-12 | Waydroid/Android compat diverts effort | 3 | 3 | 9 | Phase 5 only, extension points early, explicit non-promise | Product | Deferred |
| R-13 | License ambiguity blocks public distribution | 2 | 3 | 6 | O-2 decision by Phase 3; default proposal recorded | Product | Open |
| R-14 | Audit/log tamper or secret leakage via logs | 2 | 4 | 8 | Hash-chained audit; redaction filters; secret service isolation; log review tests | Security | Open |
| R-15 | Model file supply-chain (malicious GGUF) | 2 | 4 | 8 | Registry with SHA-256 allowlist; no auto-download; user consent | Security | Open |
| R-16 | Power/thermal policy regressions on laptops | 3 | 2 | 6 | power-profiles-daemon; thermal tests Phase 5 | Eng | Open |
| R-17 | Scope creep toward Collective/distributed features | 3 | 3 | 9 | Extension points only; roadmap gate | Product | Controlled |
| R-18 | Reproducibility drift (unpinned mirrors/packages) | 3 | 3 | 9 | snapshot.debian.org pins; signed repo; rebuild hash comparison in CI | Eng | Open |

**Top 3 active risks:** R-06 (host blockers — actionable now), R-01 (32-bit longevity),
R-04 (gateway bypass — designed for, tested in Phase 3).
