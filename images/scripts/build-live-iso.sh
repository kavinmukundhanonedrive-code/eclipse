#!/bin/sh
# Build a bootable ECLIPSE probe live ISO on a stock Linux host (CI-friendly).
# No KVM, no loop devices, no partition images: rootfs -> squashfs -> hybrid ISO.
#
# Usage (as root): images/scripts/build-live-iso.sh [out-dir]
# Output: <out-dir>/eclipse-probe-amd64.iso (+ .sha256)
#
# The debos disk-image recipe (images/probe-amd64.yaml) remains the release
# path; this script exists so the probe can be built and boot-tested without
# virtualization or BIOS changes.

set -eux

repo=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
out=${1:-"$repo/build/out"}
mkdir -p "$out"

work=$(mktemp -d)
rootfs=$work/rootfs
iso_tree=$work/iso

cleanup() {
  status=$?
  set +e
  for m in "$rootfs/dev" "$rootfs/proc" "$rootfs/sys"; do
    if mountpoint -q "$m" 2>/dev/null; then
      umount -R "$m" 2>/dev/null || umount -lR "$m" 2>/dev/null
    fi
  done
  rm -rf "$work" 2>/dev/null
  exit $status
}
trap cleanup EXIT INT TERM

mkdir -p "$rootfs" "$iso_tree/live" "$iso_tree/boot/grub"

# Debian 13 (trixie) minbase + probe packages. live-boot supplies the
# initramfs hook that mounts /live/filesystem.squashfs as the root.
mmdebstrap \
  --variant=minbase \
  --components=main \
  --include=systemd,systemd-sysv,udev,linux-image-amd64,initramfs-tools,live-boot,systemd-zram-generator,iproute2,procps,less,nano,tzdata,ca-certificates,zstd \
  trixie "$rootfs" http://deb.debian.org/debian

# Probe-only overlay: motd, zram at 25% zstd, tty1 + serial autologin.
cp -a "$repo/images/overlays/probe/." "$rootfs/"
install -m 0755 "$repo/images/scripts/probe-setup.sh" "$rootfs/usr/local/sbin/eclipse-probe-setup.sh"

mount --rbind /proc "$rootfs/proc"
mount --rbind /sys "$rootfs/sys"
mount --rbind /dev "$rootfs/dev"

chroot "$rootfs" /bin/sh -c '
  set -eux
  /usr/local/sbin/eclipse-probe-setup.sh
  update-initramfs -u -k all
'

# The initramfs mounts proc/sys/dev/run onto the real root, so those
# directories must exist in the squashfs. Unmount the build-time binds
# first, then ship the mount points empty.
for m in "$rootfs/dev" "$rootfs/proc" "$rootfs/sys"; do
  umount -R "$m" 2>/dev/null || umount -lR "$m" 2>/dev/null || true
done
mkdir -p "$rootfs/dev" "$rootfs/proc" "$rootfs/sys" "$rootfs/run"
find "$rootfs/run" -mindepth 1 -delete 2>/dev/null || true

vmlinuz=$(ls "$rootfs"/boot/vmlinuz-* | head -n 1)
initrd=$(ls "$rootfs"/boot/initrd.img-* | head -n 1)
cp "$vmlinuz" "$iso_tree/live/vmlinuz"
cp "$initrd" "$iso_tree/live/initrd.img"

mksquashfs "$rootfs" "$iso_tree/live/filesystem.squashfs" \
  -comp zstd -noappend -e boot

cat > "$iso_tree/boot/grub/grub.cfg" <<'EOF'
set default=0
set timeout=3

menuentry "ECLIPSE probe (live, 2048 MB target)" {
  linux /live/vmlinuz boot=live console=tty0 console=ttyS0,115200n8
  initrd /live/initrd.img
}
EOF

iso=$out/eclipse-probe-amd64.iso
grub-mkrescue --output="$iso" "$iso_tree"

test -s "$iso"
sha256sum "$iso" > "$iso.sha256"
ls -lh "$iso" "$iso.sha256"
