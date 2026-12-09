#!/bin/sh
# Runs inside the target chroot during image build.
set -eux

echo eclipse-probe > /etc/hostname
cat > /etc/hosts <<'EOF'
127.0.0.1	localhost
127.0.1.1	eclipse-probe
::1		localhost ip6-localhost ip6-loopback
EOF

# Probe image only: passwordless root across the virtual console and serial.
# This image is a measurement artifact and is never distributed.
systemctl enable getty@tty1.service
systemctl enable serial-getty@ttyS0.service

# Baseline-friendly: time sync and unattended upgrades are not part of the probe.
systemctl disable systemd-timesyncd.service 2>/dev/null || true