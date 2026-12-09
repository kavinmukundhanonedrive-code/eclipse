# ECLIPSE OS — Test Strategy

Principle: **a feature is complete only with reproducible test evidence on the target
profile.** No "implemented" state without a passing test artifact.

## 1. Test pyramid

| Level | Tooling | Scope | Gate |
|---|---|---|---|
| Unit | Rust `cargo test`, C++ QtTest, bats, pytest | parsers, risk classifier, router policy, schema validation | per-commit |
| Integration | pytest + D-Bus harness, tmpfs fixtures | gate↔backends, intelligenced↔router, hwd→profile | per-merge |
| System | QEMU (WHPX) scripted + VirtualBox interactive | boot, install, session, update rollback | per-milestone |
| Hardware | physical machines (lab list below) | drivers, GPU, suspend, 2 GB acceptance | per-release |
| Performance | bench harness (bootchart2, PSI, /proc sampling) | boot/login time, idle RAM, leak soak 24 h | per-release |
| Security | adversarial suite (injection corpus, replay), AppArmor profile tests | gateway invariants | per-release + Phase 3 gate |
| Regression | full matrix rerun | all of the above on both tracks | per-release |

## 2. VM matrix (Phase 1–3)

| VM | Firmware | RAM | Disk | Purpose |
|---|---|---|---|---|
| vm-uefi-std | OVMF UEFI | 4096 | 40 G | primary dev |
| vm-uefi-legacy | OVMF UEFI | **2048** | 32 G | 2 GB floor |
| vm-bios-legacy | SeaBIOS | **2048** | 32 G | BIOS boot path (32-bit-era HW proxy) |
| vm-gpu-swr | OVMF | 4096 | 40 G | llvmpipe fallback |
| vm-32-legacy | SeaBIOS | 2048 | 20 G | i386 edition (Phase 5) |

Snapshot-based: golden "installed" state per VM; destructive tests run on clones.

## 3. Essential scenarios (directive §22 mapped)

Phases noted: (1) fresh install → P1; (2) first boot → P1; (3) user creation → P1;
(4) login/logout → P1–P2; (5) desktop startup → P2; (6) app launch → P2; (7) network →
P1; (8) audio/display → P2; (9) file mgmt → P2; (10) updates → P1; (11) failed-update
recovery → P1 gate; (12) hardware detection → P1; (13) memory pressure → P1/P3;
(14) cloud AI → P3; (15) offline → P3; (16) local inference → P3; (17) tool execution →
P3; (18) approvals → P3; (19) cancellation → P3; (20) malicious/invalid tool requests →
P3.

## 4. 2 GB acceptance methodology

- Boot in VM capped at 2048 MB; measure idle RSS per service (`smem`-style accounting),
  PSI `memory` pressure at idle and under scripted load.
- Acceptance: desktop idle ≤ 550 MB; no OOM kills during 1 h light workflow; first-token
  local tiny model latency recorded; browser + AI tiny model coexistence documented.
- Real-hardware run required for release claims (R-02); VM-only results labeled as proxy.

## 5. Security testing

- Injection corpus (documents, web pages, tool outputs, fake system messages) → gateway
  must never exceed L1 without approval.
- Ticket replay/alteration; approval UI spoofing; egress allowlist (packet capture);
  AppArmor profile negative tests; secret-scanning of logs and crash dumps.
- Audit chain verification after induced failures.

## 6. Performance baselines

Suite: `tests/performance/` — records boot time (systemd-analyze), login time, idle RAM
(total + per-service), app launch (cold/warm), leak soak 24 h, update+rollback duration.
Results stored per commit in `docs/testing/reports/` (generated, not hand-edited).

## 7. Evidence rules

- Every gate produces machine-readable output (JUnit/JSON) + human summary.
- No test result may be hand-written. Fabrication is a release blocker.
- Known failures require an issue ID and are listed in release notes.

## 8. Lab hardware plan

- Dev host: HP EliteDesk 800 G2 (i7-6700, 16 GB) — amd64 primary.
- 2 GB target: one real 2 GB machine (or agreed VM proxy until acquired).
- 32-bit target: one i686 machine without SSE2 dependence preferred (for baseline truth).
- GPU coverage: Intel HD 530 (iGPU), one AMD GPU, one NVIDIA GPU (community help).
- Legacy BIOS-only machine for boot-path truth.
