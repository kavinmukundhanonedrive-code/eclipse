# ADR-0005: Storage Layout and Update Strategy — btrfs Snapshots → Atomic A/B

- **Status:** Accepted (Phase 0)
- **Date:** 2026-12-09

## Context

Requirements: recovery from failed updates, rollback where possible, 16/32/64 GB storage
targets, HDD-era hardware (Legacy profile), zero-cost tooling, dual-boot friendliness.

## Decision

**Filesystem:** btrfs with subvolumes `@` (root), `@home`, `@var`, `@snapshots`;
zstd compression on `@`/`@var`; swapfile on btrfs (2 GB Legacy / 4 GB Standard); zram as
first-tier swap (25%/50% by profile).

**Updates, staged:**
1. **Phase 1 (incremental):** apt-based updates with automatic pre/post snapshots
   (systemd hooks), boot counting, auto-rollback of `@` on failed boot
   (3 attempts), keeping last 5 root + 7 daily `@var` snapshots.
2. **Phase 1.5 (atomic):** systemd-sysupdate with signed system images, A/B root
   subvolumes (`@root_a`/`@root_b`), sd-boot entries + UKIs (UEFI); GRUB mirrored
   entries for legacy BIOS. Images signed with project keys (minisign/openssl);
   verification at update time.
3. **Recovery partition:** small (1 GB) read-only recovery environment (self-contained
   squashfs + repair tooling) installed alongside; always bootable.

**Dual-boot:** Calamares performs GPT/ESP-aware partitioning; existing Windows ESP
reused, never wiped; manual partitioning available. Bootloader install options documented
per firmware type.

**Policy for L1+ AI mutations:** pre-execution snapshot ref recorded in the audit entry
(ADR-0004), enabling `eclipse-gate` rollback.

## Consequences

- Positive: real rollback story without OSTree complexity; validated by design for
  HDD-era machines; atomic updates later without re-architecting.
- Negative: btrfs on 32-bit legacy machines adds snapshot overhead; sysupdate maturity
  must be validated; NVRAM/boot-entry edge cases on cheap firmware.
- Mitigation: snapshot size caps + pruning; extensive boot-failure drills in Phase 1
  acceptance; GRUB fallback path tested on BIOS-only VMs.

## Alternatives

- **ext4 + Timeshift:** simpler but snapshot-based rollback of a *running* update story
  is weaker; rejected.
- **OSTree/Silverblue-style from day one:** strong, but forces packaging model changes
  and adds ecosystem weight for v1; deferred.
- **RAUC:** good for embedded; sysupdate is systemd-native and simpler for desktop.

## Capacity plan (estimates)

Base install 3.5–5 GB; snapshots reserve ~15% of root volume; models stored in
`~/.local/share/eclipse/models` (user-controlled, outside root snapshots).
