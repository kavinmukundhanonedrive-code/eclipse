# ADR-0002: Desktop Stack — KWin (Wayland) + Custom Qt6/QML Shell

- **Status:** Accepted (Phase 0)
- **Date:** 2026-12-09

## Context

The desktop must be distinctive ("not an ordinary Linux desktop with a wallpaper"),
performant on 2 GB, accessible, and maintainable by one developer. Investigated:
from-scratch wlroots compositor, GNOME/mutter extensions, KWin + custom shell,
Hyprland-based shell, Electron/WebTech shell.

## Decision

- **Compositor/WM:** KWin on Wayland (amd64: Plasma 6 line; 32-bit: 5.27 line).
- **Shell:** custom Qt6/QML applications — panel, launcher, overview, notification
  center, lock screen, OSD, settings, file manager — as ordinary Wayland clients.
- **Identity:** ECLIPSE visual language implemented in QML (custom theme, typography,
  motion spec); custom window decorations via KWin decoration plugin; effects selectable
  at three levels (off / balanced / cinematic) mapped to hardware profile.
- Shell talks to KWin only through stable Wayland protocols + KDE scripting where
  unavoidable; shell must remain compositor-replaceable.

## Consequences

- Positive: years of compositor maturity (multi-monitor, fractional scaling, VRR,
  input, screen sharing) for free; effort concentrates on the *experience*; QML delivers
  cinematic visuals with GPU acceleration; the same QML codebase can target Qt 5.15/6 via
  a compatibility layer for the 32-bit track (limited features there).
- Negative: KWin is a large dependency; deep customizations may fight upstream
  assumptions; Qt/KF licensing (LGPL) and upgrade churn must be tracked.
- Mitigation: shell components are independent binaries; a "shell compatibility layer"
  isolates KWin-specific code behind one interface (`eclipse-wm-bridge`), so a future
  wlroots compositor remains possible without rewriting UX.

## Alternatives considered

- **wlroots from scratch:** full control, but re-implementing compositing, input, DRM
  leasing, screen capture is a multi-year solo effort; rejected for v1.
- **GNOME/mutter + extensions:** extension API fragility and weak identity control;
  rejected.
- **Hyprland:** excellent tiling UX but opinionated; as a compositor it offers less
  programmatic shell integration; kept as R&D candidate for a "power" session.
- **Electron/WebTech shell:** RAM cost violates the 2 GB budget; rejected.

## Notes

Idle RAM budgets: Standard ≤ 750 MB, Legacy ≤ 550 MB (effects off). CI benchmark in
Phase 2 enforces these numbers.
