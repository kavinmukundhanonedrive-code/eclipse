# ECLIPSE OS — Development Environment Setup

Target host: **HP EliteDesk 800 G2 DM, i7-6700, 16 GB RAM, Windows 10 Pro** (current machine).
Work through the steps in order; after each, re-run `scripts/check-host.sh`.

---

## Step 1 — Enable VT-x / VT-d in BIOS (blocker)

Without this, WSL2, VirtualBox and any performance VM will not run.

1. Shut down completely (not restart).
2. Power on; press **F10** repeatedly for the HP BIOS setup.
3. Go to **Advanced → System Options → Virtualization Technology (VTx)** → **Enabled**.
4. Also enable **VTd** (same menu or under Security) if present.
5. Save and exit (**F10 → Yes**).

Verify: Task Manager → Performance → CPU → bottom-right shows **Virtualization: Enabled**.

## Step 2 — Secure ≥ 100 GB free storage (blocker)

Current C: has ~24 GB free — insufficient for VM disks + ISO builds.

Preferred options:
- **Add an M.2 SSD (best):** the 800 G2 DM has an M.2 2280 slot. A 500 GB NVMe is the
  single best upgrade for this project (build speed + space). Install, then use it for
  VMs/builds (e.g., `E:\eclipse\`).
- **External USB 3.0 SSD (≥ 250 GB):** plug into a blue USB 3 port; use for VM images.
- **Free up C::** Disk Cleanup (system files), uninstall unused software, move media.
  Goal: ≥ 100 GB free.

Never partition/reformat the existing disk without a full backup. All Phase 1 tests run
in VMs until install testing intentionally targets real hardware.

## Step 3 — Install WSL2 with Debian 13 (build environment)

Open **PowerShell as Administrator**:

```
wsl --install -d Debian
```

Reboot when prompted. After reboot, Debian finishes setup — create your Linux user.
Then enable systemd and update:

```
# in the Debian prompt:
sudo tee /etc/wsl.conf >/dev/null <<'EOF'
[boot]
systemd=true
EOF
sudo apt update && sudo apt full-upgrade -y
```

Back in PowerShell: `wsl --shutdown`, reopen Debian, verify `systemctl --version` works.

## Step 4 — Install build toolchain (inside WSL Debian)

```
sudo apt install -y build-essential git debos debootstrap mmdebstrap \
  qemu-user-static btrfs-progs squashfs-tools dosfstools mtools \
  shellcheck bats python3-venv aptly minisign gnupg
```

Debos builds ECLIPSE images. Keep WSL memory bounded — create `C:\Users\rajan\.wslconfig`:

```
[wsl2]
memory=6GB
processors=4
swap=2GB
```

(`wsl --shutdown` to apply.)

## Step 5 — Install a VM for boot testing

Recommended — VirtualBox 7 (GUI, snapshots, easy 2048 MB profiles):

```
winget install Oracle.VirtualBox
```

Alternative — QEMU for scripted tests (after VT-x is on, Windows Hypervisor Platform
gives near-native speed):

```
winget install SoftwareFreedomConservancy.QEMU
```

Verify VT-x: VirtualBox → Help → About, or `VBoxManage list hostinfo`.

## Step 6 — Get the repository and run the gate

```
cd C:\Users\rajan\Documents\Qoder\2026-12-09\d2d4fafa
bash eclipse/scripts/check-host.sh
```

Repeat until all checks show `[PASS]`. `[WARN]` items are optional until the phase that
needs them.

## Step 7 — First verifiable milestone (E2)

Inside WSL Debian, build a stock minimal Debian 13 image with debos (recipe to be added
in Phase 1, `build/`), boot it in VirtualBox with **2048 MB RAM / 2 CPUs**, and confirm
login. This validates: WSL toolchain → image → VM boot → 2 GB floor. Record measured
boot time and idle RAM in `docs/testing/reports/`.

## Acceptance for Phase 1 start

- `check-host.sh` reports 0 FAIL.
- WSL Debian has systemd + debos.
- VirtualBox starts a VM (any) successfully.
- ≥ 100 GB free on the volume used for VMs/builds.
