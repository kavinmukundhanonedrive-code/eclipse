# ECLIPSE OS — Dependency Map

All versions are **proposed pins**; Phase 1 locks them per release track.

## Internal components (owned by ECLIPSE)

| Component | Repo path | Language | Depends on |
|---|---|---|---|
| `eclipse-session` | `desktop/shell` | Rust/QML | KWin, D-Bus, portals |
| `eclipse-shell` (panel/overview/launcher) | `desktop/shell` | C++/QML | KF6, Wayland protocols |
| `eclipse-notifications` | `desktop/notifications` | C++/QML | KF6, libnotify protocol |
| `eclipse-settings` | `desktop/settings` | C++/QML | D-Bus services |
| `eclipse-files` | `desktop/file-manager` | C++/QML | KIO/KF6, gate (mutations) |
| `eclipse-hwd` | `system/hardware` | Rust | udev, sysfs/proc/DMI |
| `eclipse-intelligenced` | `intelligence/orchestration` | Rust | router, context, gate client |
| `eclipse-router` (crate) | `intelligence/routing` | Rust | provider traits |
| `eclipse-gate` | `intelligence/gateway` | Rust | PackageKit, systemd D-Bus, polkit |
| `eclipse-auditd` | `system/services` | Rust | journald, btrfs refs |
| `eclipse-secrets` | `system/services` | Rust | systemd-creds, kernel keyring |
| `eclipse-update` | `system/services` | Rust | apt, btrfs, (later) sysupdate |
| `eclipse-recovery` | `installer`/`system` | shell/Rust | squashfs image |

## Upstream platform (amd64 track: Debian 13)

| Component | Version (trixie) | License | Role |
|---|---|---|---|
| Linux kernel | 6.12.x LTS | GPL-2.0 | base kernel, no custom patches |
| systemd | 257.x | LGPL-2.1 | init, journald, oomd, sysupdate, creds |
| KWin | 6.x (Plasma 6) | GPL-2.0+ | Wayland compositor/WM |
| KDE Frameworks | 6.x | LGPL-2.1+ | shell building blocks |
| Qt | 6.8.x | LGPL-3.0/GPL | UI toolkit |
| PipeWire / WirePlumber | 1.2+/0.5+ | MIT | audio |
| NetworkManager | 1.50.x | GPL-2.0+ | networking |
| PipeWire portals / xdg-desktop-portal | current | LGPL | sandbox integration |
| polkit | 126 | LGPL-2.0 | privilege mediation |
| PackageKit | 1.2.x | GPL-2.0+ | package ops via D-Bus |
| AppArmor | 4.x | GPL-2.0 | MAC |
| btrfs-progs | 6.x | GPL-2.0 | snapshots |
| Calamares | 3.3.x | GPL-3.0 | installer |
| Flatpak | 1.16.x | LGPL-2.1 | sandboxed apps |
| llama.cpp | pinned tag | MIT | local inference |
| whisper.cpp | pinned tag | MIT | STT (optional) |
| piper | pinned tag | MIT | TTS (optional) |
| dbus | 1.16.x | GPL-2.0+/AFL | IPC |
| Rust toolchain | 1.8x (msrv pin) | MIT/Apache-2.0 | internal builds |

## Legacy 32-bit track (Debian 12 bookworm i386)

Frozen equivalents: kernel 6.1 LTS, Plasma 5.27/KF5/Qt 6.4, PipeWire 0.3.65,
NetworkManager 1.42, polkit 122, AppArmor 3.0. Our shell must build against KF5/Qt
5.15+ subset (compat layer). llama.cpp builds on i686; tiny models only.

## Build tooling (host-side, not shipped)

| Tool | Purpose |
|---|---|
| debos | reproducible image builds (primary) |
| live-build | fallback live ISO path |
| debootstrap / mmdebstrap | rootfs bootstrap |
| aptly | signed apt repository |
| minisign / openssl | image + repo signing |
| qemu-system-x86_64 + WHPX | scripted boot tests |
| VirtualBox 7 | interactive boot/install testing (2048 MB profiles) |
| shellcheck, clippy, rustfmt, clang-format | lint gates |
| bats / pytest | script + integration tests |

## External service integrations (runtime, user-authorized)

| Service class | Protocol | Data sent |
|---|---|---|
| Cloud LLM (BYO key) | HTTPS, OpenAI-compatible / Anthropic adapter | prompt + explicitly attached context only |
| Voice cloud (optional, off by default) | HTTPS | audio segment only, per-request consent |
| Update mirrors | HTTPS | standard apt metadata |

No telemetry, no analytics endpoints in v1. Network egress from intelligence daemons is
limited by AppArmor + gateway policy to configured provider domains.

## Dependency policy

- Pin every shipped version in `packaging/pins/<track>.txt`.
- Track licenses; no GPL-incompatible linking with our LGPL shell.
- Security updates: watch Debian security tracker per track; monthly review.
- Model files: registry entries with SHA-256 + size; user-initiated downloads only.
