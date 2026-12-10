# ECLIPSE OS — Phase 0 Engineering Assessment

**Status:** Phase 0 deliverable — engineering reconnaissance
**Date:** 2026-12-09
**Author:** Principal OS architect (AI engineering agent)
**Scope:** Feasibility, foundation selection, technology stack, architecture, resource planning, roadmap, immediate next steps.

> Measured values are marked **[measured]**. Everything else is an engineering **estimate** and must be validated in Phase 1.

---

## 0. Executive summary

The project is **feasible as specified**, with three hard constraints that need explicit
engineering decisions rather than optimism:

1. **Native x86-32 edition.** Debian demoted i386 to a *partial* architecture from
   Debian 13 (trixie) onward — i386 is built for chroots/containers/multiarch, not as a
   bootable release architecture. Only **Debian 12 (bookworm)**, the last release where
   i386 was a full architecture, supports a native 32-bit edition. Recommended policy: a
   **separate, frozen "Legacy 32-bit Edition" branch based on the bookworm i386 stack**,
   maintained by ECLIPSE, with a documented end-of-support date (Debian LTS coverage to
   mid-2028, then ECLIPSE-maintained or retired). This is honest, deliverable, and does
   not compromise the amd64 flagship.
2. **2 GB RAM target.** Achievable for the desktop (idle budget ≤ 550 MB is realistic),
   but local LLM inference on 2 GB is limited to sub-1B models with aggressive
   load/unload. The Legacy profile must be **cloud-first for AI, local-tiny-optional**.
   This matches the directive's own hardware table and will be stated plainly in the
   compatibility matrix.
3. **Development host readiness.** The current host (HP EliteDesk 800 G2, i7-6700,
   16 GB) is adequate, but **VT-x is disabled in firmware [measured]**, **24 GB free of
   258 GB [measured]**, and no WSL/VM/QEMU tooling is installed [measured]. These are
   user-action blockers, not architecture blockers. Required setup is specified in
   `docs/development-environment.md`.

**Foundation recommendation:** **Debian 13 (trixie) amd64** as the primary base, built
reproducibly with debos, with a second frozen **Debian 12 i386** branch for the 32-bit
edition. Arch and Ubuntu were evaluated and rejected against the confirmed requirements
(details in ADR-0001).

**Desktop recommendation:** Wayland + **KWin as compositor/WM** (reused, mature) with a
**custom Qt6/QML shell** (own panel, launcher, overview, notifications, lock screen,
settings, file manager) — a distinct desktop built on proven infrastructure instead of a
from-scratch compositor that one person cannot maintain. ADR-0002.

**Intelligence recommendation:** A per-user, unprivileged Rust daemon
(`eclipse-intelligenced`) with llama.cpp as the local runtime, a provider-agnostic cloud
adapter, a routing policy engine, and a **separate execution gateway** that no model can
bypass. No root-level AI process exists by design. ADR-0003, ADR-0004.

---

## A. Feasibility assessment

| Requirement | Verdict | Difficulty | Key risk / caveat |
|---|---|---|---|
| Linux distro, custom DE (x86-64) | Feasible | High | Scope: a DE is the largest single workstream |
| 2 GB RAM minimum target | Feasible with policy | High | AI must not be resident on Legacy; measured budget required |
| Native x86-32 edition | Feasible, time-boxed | Very high | Frozen bookworm i386 base; no modern stack upstream after 2028 |
| 32-bit app compat on amd64 | Feasible | Low–Med | Debian multiarch i386 (partial arch from trixie) works well |
| Cloud flagship intelligence | Feasible | Medium | Provider choice + API budget (BYO key / self-host); zero-cost constraint |
| Local intelligence | Feasible | Medium | Tiny models on 2 GB; CPU inference only on this hardware class |
| Deep OS integration | Feasible, must be bounded | High | D-Bus interfaces + event streams; never kernel-space AI |
| Execution gateway | Feasible | High | The security core; must be built early, not bolted on |
| Windows app compat (Wine/Proton) | Feasible as secondary | Medium | No "complete compatibility" promise; GPU/32-bit caveats |
| Android app compat | Feasible as optional | Very high | Waydroid needs binder, kernel modules, Wayland; heavy on 2 GB |
| Reproducible images | Feasible | Medium | debos + pinned mirrors + signed apt repo |
| Recovery from failed update | Feasible | Medium | btrfs snapshots + boot counting; atomic updates in Phase 1.5 |
| Voice interaction | Feasible optional | Medium | whisper.cpp tiny/base + piper TTS; off by default |

**Difficult requirements, ranked:** (1) native 32-bit edition, (2) local AI on 2 GB,
(3) custom desktop at professional quality, (4) gateway security correctness,
(5) Android compat. Items 1 and 2 are *policy* problems with honest answers; 3 and 4 are
*engineering volume* problems; 5 is correctly deferred.

---

## B. Environment reconnaissance **[measured]**

### Host machine

| Component | Value |
|---|---|
| System | HP EliteDesk 800 G2 DM 65W (mini desktop) |
| CPU | Intel Core i7-6700 (Skylake, 4C/8T, 3.4–4.0 GHz) |
| Virtualization | VT-x supported by CPU (`VMMonitorModeExtensions=True`, SLAT=True) but **disabled in firmware** (`VirtualizationFirmwareEnabled=False`) |
| RAM | 16 GB DDR4-2133 (2× 8 GB Micron) |
| GPU | Intel HD Graphics 530 (integrated only; no discrete GPU) |
| Storage | 1× 1 TB HGST HTS721010A9E630 (7200 rpm 2.5" HDD) |
| OS | Windows 10 Pro 22H2 (19045) |
| Free space | C: 258 GB total, **24 GB free (92% used)** |

### Toolchain presence

| Tool | Status |
|---|---|
| git 2.43, Node 24.22, npm 12, Python 3.12/3.13, curl 8.4, winget | present |
| WSL / WSL2, Docker, Podman, QEMU, VirtualBox, VMware, gcc, make, 7z | **absent** |

### Consequences (blocking for Phase 1)

- **B-1 VT-x disabled.** Install VirtualBox/QEMU or WSL2 requires it. Action: enable
  `Intel Virtualization Technology` (and VT-d) in BIOS (HP: F10 at boot). User action.
- **B-2 Disk capacity — resolved.** D: (second partition, same 1 TB HDD) has
  **163 GB free [measured]**. All VMs, ISOs and build artifacts move to `D:\ECLIPSE`
  (one-time elevated folder creation; D: root is admin-only). C: stays at 92% and is no
  longer used for heavy artifacts. Note: same physical disk → capacity solved, throughput
  unchanged; an optional M.2 NVMe remains a speed upgrade, not a blocker.
- **B-3 No build environment.** Install WSL2 + Debian 13 with systemd for reproducible
  build tooling (debos, debootstrap, signing); install VirtualBox 7 for boot testing.
  Steps in `docs/development-environment.md`.
- **B-4 IPMI/PSU note.** EliteDesk G2 DM has a 65 W external brick — fine for CI-less
  local builds, but sustained full-core Linux kernel builds will be slow on this HDD.
  Expect build times measured in tens of minutes; acceptable for solo cadence.

---

## C. Linux foundation selection

Detailed reasoning in `docs/decisions/ADR-0001-linux-foundation.md`. Summary:

| Criterion (weight) | Arch | Debian | Ubuntu LTS |
|---|---|---|---|
| Native i386 edition feasible | ✗ (i686 dropped 2017; archlinux32 is a community fork) | ✓ only via 12/bookworm (13 = partial i386) | ✗ (no 32-bit installs since 19.10) |
| amd64 modern desktop stack | ✓ newest | ✓ (trixie: Plasma 6.x, Qt 6.8, kernel 6.12) | ✓ |
| Reproducible image tooling | ✓ archiso | ✓✓ debos/live-build/mkosi | ✓ live-build |
| Long-term maintenance burden | ✗ rolling, breaking changes | ✓ stable + LTS + security team | ✓ LTS + HWE |
| Footprint discipline (2 GB) | ✓ | ✓ | ✗ (snapd, telemetry defaults, larger base) |
| Multiarch / 32-bit libs | partial | ✓✓ (i386 multiarch) | partial |
| Ecosystem neutrality | ✓ | ✓ | corporate coupling |
| Solo-dev operability | ✓ | ✓✓ (largest docs/testing corpus) | ✓ |

**Recommendation: Debian.** Two-track policy:
- **amd64 flagship:** Debian 13 (trixie), kernel 6.12 LTS, Plasma 6/KF6, PipeWire 1.x.
- **Legacy 32-bit edition:** Debian 12 (bookworm) i386 frozen stack (Plasma 5.27,
  KF5, Qt 6.4), security via Debian LTS until ~2028; ECLIPSE-maintained thereafter or
  retirement announced at least 12 months ahead. The 32-bit edition is a *separate
  release artifact*, not an afterthought.

Arch is rejected primarily on the 32-bit requirement and long-term public-distro
maintenance; Ubuntu on the 32-bit requirement and footprint/telemetry defaults.

---

## D. Technology stack recommendation

Full matrix with pinning and licenses: `docs/architecture/dependency-map.md`.

| Layer | Choice | Rationale |
|---|---|---|
| Kernel | Debian kernel 6.12 LTS, **no custom patches initially** | Directive: don't modify kernel to claim custom kernel. Revisit only if hardware needs it; patches isolated + documented |
| Init/service mgmt | systemd (units, journald, coredump, homed, oomd, timesyncd) | Mature; oomd covers memory-pressure policy; user services for AI |
| Boot (UEFI) | systemd-boot + UKIs, signed (own keys, optional SB) | Simple A/B, measured boot, rollback-friendly |
| Boot (legacy BIOS) | GRUB2, mirrored entries | 2 GB-era machines are often BIOS-only; must boot there |
| Bootloader security | Secure Boot self-signed shim/MOK; documented enrollment | No machine owner lockout; user-controlled |
| Display server | Wayland only (XWayland for legacy apps) | Modern, secure; X11 dropped as session default |
| Compositor/WM | **KWin (Wayland)** as library/compositor + custom shell | Mature compositing, scripting, effects; shell stays replaceable (separate Wayland clients) |
| Desktop toolkit | Qt 6 / QML + KDE Frameworks 6 | GPU-accelerated declarative UI; best C++/QML balance for a cinematic shell |
| Shell components | Custom QML: panel, launcher, overview, notifications, lock, on-screen OSD; own settings app and file manager (Qt) | Distinct identity; reuses KWin for window mgmt |
| Audio | PipeWire + WirePlumber | Standard, low latency |
| Networking | NetworkManager (+ nmcli D-Bus) | Mature, integrates with settings UI |
| Hardware detect | udev/hwdb + own `eclipse-hwd` daemon (Rust, sysfs/proc/DMI) | Profile selection (Legacy→Performance), model routing input |
| Power | systemd + power-profiles-daemon + tuned-style sysctls | Adaptive profiles |
| Storage/FS | **btrfs** subvolumes + zram + swapfile | Snapshots→rollback; compression helps HDD I/O; SSD-agnostic |
| Updates | Phase 1: apt + btrfs pre/post snapshots; Phase 1.5: systemd-sysupdate A/B signed images | Incremental path without blocking early delivery |
| Installer | Calamares (Qt) on live image, preseeded | Proven; dual-boot with Windows preserved (ESP handling) |
| Image build | **debos** in WSL2/VM; pinned snapshots.debian.org | Reproducible, Debian-native |
| Packaging | dpkg/apt for OS; **Flatpak** for third-party apps; distrobox optional for dev | Sandboxing + familiar workflows |
| AI local runtime | **llama.cpp** (GGUF, CPU-first; Vulkan/Metal later) | Zero-budget, broad HW, tiny-model friendly |
| AI cloud | Provider-agnostic client (OpenAI-compatible + Anthropic adapter) | No lock-in; BYO key or self-host |
| AI orchestration | `eclipse-intelligenced` (Rust, tokio), per-user | Memory-safe daemon, small footprint, cancellation-first |
| Execution gateway | `eclipse-gate` (Rust), per-user broker + polkit for privilege | Enforces risk classes independently of the model |
| IPC | D-Bus (control plane) + Unix sockets (streaming tokens) | Standard permissions model |
| Security | AppArmor, seccomp, systemd hardening, polkit, Flatpak sandbox, userns policy | Debian-native; auditable |
| Secrets | systemd-creds + `eclipse-secrets` keyring service | Keeps secrets out of model context |
| Observability | journald + structured audit log (append-only, hash-chained) | Auditability requirement |
| Speech (optional) | whisper.cpp (STT), piper (TTS) | Offline, optional |
| Windows compat | Wine/Proton integration | Phase 5, secondary |
| Android compat | Waydroid | Phase 5, optional, honest limits |

**Rejected:** building a compositor on wlroots from scratch (multi-year for one person);
Electron/WebTech shell (RAM cost, violates resource discipline); GNOME/mutter extensions
(not custom enough, fragile); Snap-first packaging (footprint, directives conflict).

---

## E. System architecture

Component-level detail and diagrams: `docs/architecture/system-architecture.md`.
Summary of trust boundaries:

```
 [models: local llama.cpp]   [cloud APIs]
            \                  /
         eclipse-router (policy: offline-first, privacy, cost)
                        |
              eclipse-intelligenced  (per-user, unprivileged)
              - context manager, planner, tool selector
                        |
              ActionProposal (JSON Schema, risk-classed)
                        |
                 eclipse-gate  (per-user broker)
        validate → risk class → approve? → execute → audit → verify
          |            |             |                         |
   PackageKit    file broker    systemd D-Bus / polkit     audit log
   (apt/Flatpak)  (atomic ops)      (services)         (append-only)
                        |
        Desktop shell (KWin + QML apps)  ←→  user approvals, telemetry, hw profile
```

**Invariants:**
1. No AI component runs as root. Privilege exists only through polkit-authenticated
   system D-Bus calls triggered by `eclipse-gate`.
2. The model emits *proposals*, never commands. Schema-validated, risk-classed.
3. L0–L1 (read-only / reversible user-scope) auto-run with audit; **L2 (consequential)
   requires explicit user approval; L3 (system/security/destructive) requires polkit
   authentication + typed confirmation**. Approvals are desktop UI, not model chat.
4. Intelligence daemons are user services → AI crash cannot take down PID 1 or the
   session; cgroup caps + oomd protect the desktop.
5. Third-party app data stays sandboxed (Flatpak). The gateway cannot read arbitrary
   files on behalf of the model; file operations go through a brokered, path-allowlisted
   interface with atomic writes and undo records.

---

## F. Resource planning (estimates — validate in Phase 1)

Target amd64 *Standard* profile unless stated; "Legacy" = 2 GB profile.

| Item | Estimate | Notes |
|---|---|---|
| Live ISO (compressed, zstd) | 1.6–2.2 GB | desktop + core; no models |
| Installed footprint | 3.5–5 GB | btrfs zstd compresses ~1.6–2× |
| Install target (abs / practical) | 16 GB / 32 GB | well within spec; 64 GB recommended |
| Boot to login (HDD) | 15–25 s | HDD-bound; SSD much faster |
| Idle RAM — base OS | 90–140 MB | systemd + network + audio |
| Idle RAM — desktop (KWin+QML shell) | +250–450 MB | effects off on Legacy: ~250 MB |
| Idle RAM — portals/session services | +60–90 MB | |
| **Desktop idle total (Standard)** | **450–750 MB** | measured target in Phase 2 |
| **Desktop idle total (Legacy)** | **≤ 550 MB** | hard budget, enforced by CI bench |
| Local tiny model (0.5B, Q4) RSS | 350–600 MB | on-demand only on Legacy |
| Local small model (1.5–3B, Q4) | 1.0–2.2 GB | Standard/Advanced only |
| zram | 25% (Legacy) / 50% (Std+) of RAM | lz4/zstd policy by profile |
| Swapfile | 2 GB (Legacy) / 4 GB (Std) | btrfs swapfile, second tier after zram |
| Cloud latency (typical) | 0.8–3 s first token | network-dependent |
| Local tiny-model first token | 0.3–1.5 s | CPU, 4 threads |
| Background service budget | ≤ 120 MB RSS total | enforced by design review |
| **OS reserve on the 2 GB machine** | **≤ 1024 MB total** (owner, 2026-12-10) | hard acceptance rule: shell, services, daemons, zram working set, page cache pressure — all inside 1 GB; the remaining ~1 GB belongs to the user's apps. Measured probe base: 182 MiB idle |

**2 GB strategy:** the acceptance rule is a hard split — the whole OS runs inside
**1 GB**, and the other ~1 GB is the user's (apps, browser tabs). Idle should sit far
below the reserve (probe base: 182 MiB). Legacy profile disables compositor effects,
uses single-workspace default, cloud-first AI, local models unloaded after 5 min idle,
zram 512 MB, browser is the realistic ceiling. This is stated honestly in the hardware
matrix. zram's compressed data lives in RAM, so its working set counts against the
1 GB reserve.

---

## G. Development plan

| Phase | Deliverable | Exit criteria (gate) | Est. (part-time solo+AI) |
|---|---|---|---|
| **0. Recon/architecture** (this doc) | Assessment, ADRs, repo, test strategy, risk register | Reviewed + host blockers cleared | complete |
| **1. Bootable foundation** | Reproducible amd64 image: systemd-boot UEFI + GRUB BIOS, Calamares install, btrfs subvols, NM/PipeWire, first user, snapshot rollback | Boots in VM (2048 MB), installs, logs in, survives a failed-update rollback drill | 4–8 weeks |
| **2. Desktop MVP** | KWin session + custom QML shell: panel, launcher, notifications, settings, file manager, lock, overview; terminals; measured idle RAM | Daily-drivable in VM; Legacy idle ≤ 550 MB; no AI required | 3–6 months |
| **3. Intelligence core** | intelligenced + router + cloud adapter + llama.cpp + context store + **gateway** + approvals UI + audit | L0–L3 enforcement demo; injection test suite green; AI crash ≠ session crash | 2–4 months |
| **4. Automation** | Planner, multi-step workflows, file ops broker, system diagnostics, dev workflows, verification, voice (optional) | 3 scripted end-to-end tasks with audit + rollback evidence | 2–4 months |
| **5. Compatibility/optimization** | x86-32 Legacy edition (bookworm i386), GPU matrix, low-mem tuning, Wine, Waydroid eval | 32-bit boots + desktop on real hardware; 2 GB acceptance suite | 3–6 months |
| **6. Release prep** | Installer polish, recovery, docs, SB signing, matrix, security assessment, perf reports | Public-beta checklist complete | 2–3 months |

**Critical path:** gateway + desktop shell. Kernel work is deliberately off the critical
path. Total to public beta: **~14–24 months part-time** — stated honestly.

---

## H. Immediate next steps (first verifiable task)

1. **User environment unblock (user actions, ~1–2 h):**
   - Enable VT-x/VT-d in BIOS (HP F10).
   - Secure ≥ 100 GB free storage for VM + build artifacts.
   - Install WSL2 + Debian 13 (systemd) and VirtualBox 7 — numbered steps in
     `docs/development-environment.md`.
2. **Engineering task E1 (this repository):** the host-readiness checker
   `scripts/check-host.sh` — already written; run it after each setup step until all
   gates PASS.
3. **Engineering task E2:** build a *stock* Debian 13 minimal image with debos in WSL2
   and boot it in VirtualBox at **2048 MB** — this proves the toolchain, the virtualization
   path, and the memory floor before any ECLIPSE code exists.
4. **Engineering task E3:** first ADR-backed skeleton: systemd unit layout for
   `eclipse-intelligenced` and `eclipse-gate` with hardened unit files and a hello-world
   D-Bus interface (no AI yet) — proves the privilege boundary early.

Do not start Phase 2 UI work before Phase 1's boot/install/rollback gate passes.

---

## Open decisions requiring product input

| ID | Decision | Recommendation | Impact if deferred |
|---|---|---|---|
| O-1 | Cloud AI provider + budget model | BYO API key, provider-agnostic; default adapter OpenAI-compatible | Blocks Phase 3 cloud path only |
| O-2 | Project license | GPL-3.0-or-later for OS components; Apache-2.0 for SDK/protocol schemas | Blocks public distribution, not development |
| O-3 | 32-bit edition scope | Frozen bookworm i386 desktop, EOL ~2028 or ECLIPSE-maintained | Shapes Phase 5 budget |
| O-4 | Test hardware for 2 GB validation | One real 2 GB-era machine (or agreed VM-only proxy) | Affects "validated" claims |

These are recorded, not blocking; work proceeds on the recommendations.
