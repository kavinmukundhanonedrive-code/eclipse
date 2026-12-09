#!/bin/sh
# Runs inside the target chroot during image build.
# debos attaches the image as /dev/vda inside fakemachine.
set -eux

sed -i 's|^GRUB_CMDLINE_LINUX=""|GRUB_CMDLINE_LINUX="console=tty0 console=ttyS0,115200"|' /etc/default/grub
grep -q '^GRUB_CMDLINE_LINUX="console=' /etc/default/grub

grub-install --target=i386-pc --recheck /dev/vda
grub-mkconfig -o /boot/grub/grub.cfg