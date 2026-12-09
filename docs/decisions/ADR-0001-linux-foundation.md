# ADR-0001: Linux Foundation — Debian (two-track)

- **Status:** Accepted (Phase 0)
- **Date:** 2026-12-09
- **Deciders:** Project owner (pending ratification), OS architect

## Context

Confirmed requirements include a native x86-32 edition, 2 GB minimum target, custom
desktop, reproducible images, and long-term maintainability by one developer + AI agents.
Verified fact: from Debian 13 (trixie, released 2025-08-09), i386 is a **partial
architecture** (chroot/container/multiarch only, per debian-devel), while Debian 12
(bookworm) was the last release with i386 as a full release architecture. Ubuntu has not
shipped a 32-bit install since 19.10. Arch discontinued i686 in 2017 (archlinux32 is a
community fork).

## Decision

1. **amd64 flagship:** Debian 13 (trixie) as base; kernel 6.12 LTS; Plasma 6/KF6/Qt 6.8,
   PipeWire 1.x. Built reproducibly with debos against snapshot.debian.org.
2. **Legacy 32-bit edition:** a separate, frozen branch on **Debian 12 (bookworm) i386**
   (Plasma 5.27/KF5/Qt 6.4), maintained by ECLIPSE, security via Debian LTS (to ~mid-2028)
   and ECLIPSE maintenance thereafter or a ≥12-month retirement notice.
3. 32-bit application compatibility on amd64 uses Debian i386 multiarch (valid under the
   partial-arch policy).
4. Every mirror and package version is pinned; our own signed apt repository (aptly)
   carries ECLIPSE packages for both tracks.

## Consequences

- Positive: only option that satisfies the 32-bit requirement with a real, bootable
  base; best reproducibility tooling (debos/live-build/mkosi); LTS security process;
  smallest credible footprint; largest documentation corpus for a solo maintainer.
- Negative: bookworm i386 desktop stack is frozen (no Plasma 6); two release tracks double
  some QA; Debian's i386 partial status means no upstream installer/kernel updates for
  i386 beyond LTS — ECLIPSE owns that risk explicitly.
- Mitigation: shared source for shell/gateway/intelligence (Rust and Qt5/6-compatible
  subset), single CI matrix entry per track, EOL policy documented in the compatibility
  matrix from day one.

## Alternatives considered

- **Arch:** best iteration speed, but fails the native-32-bit requirement and imposes
  rolling-release maintenance on a public distro; rejected.
- **Ubuntu LTS:** fails native 32-bit; snap-first ecosystem conflicts with footprint and
  privacy defaults; rejected.
- **Build own base from LFS:** unbounded maintenance; rejected.

## References

- debian-devel "Future of i386" (2025-02): i386 is a partial architecture from trixie.
- Debian 13 released 2025-08-09; distro-tracker i386 package pages exist for trixie.
