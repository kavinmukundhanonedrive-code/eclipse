#!/usr/bin/env sh
# ECLIPSE OS — host readiness checker (Windows 10/11 + Git Bash)
# Usage:  bash scripts/check-host.sh
# Exit code = number of FAILs (0 = Phase 1 development host ready).

fails=0
warns=0

pass() { printf '[PASS] %s\n' "$1"; }
warn() { printf '[WARN] %s\n' "$1"; warns=$((warns + 1)); }
fail() { printf '[FAIL] %s\n' "$1"; fails=$((fails + 1)); }

have() { command -v "$1" >/dev/null 2>&1; }
psh() { powershell.exe -NoProfile -Command "$1" 2>/dev/null | tr -d '\r' | tr -d '\0' | head -1; }

echo "ECLIPSE OS — host readiness"
echo "==========================="

# --- OS ---
os_name=$(psh "(Get-CimInstance Win32_OperatingSystem).Caption")
echo "Host OS: ${os_name:-unknown}"

# --- CPU cores ---
cores=${NUMBER_OF_PROCESSORS:-0}
if [ "$cores" -ge 4 ] 2>/dev/null; then
  pass "CPU cores: $cores (>= 4)"
else
  warn "CPU cores: $cores (< 4; builds will be slow)"
fi

# --- RAM ---
ram_kb=$(psh "[int64]((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory)/1KB")
if [ -n "$ram_kb" ] && [ "$ram_kb" -gt 0 ] 2>/dev/null; then
  ram_gb=$((ram_kb / 1048576))
  if [ "$ram_gb" -ge 12 ]; then
    pass "RAM: ${ram_gb} GB (>= 12 GB)"
  elif [ "$ram_gb" -ge 8 ]; then
    warn "RAM: ${ram_gb} GB (8-11 GB; use .wslconfig caps)"
  else
    fail "RAM: ${ram_gb} GB (< 8 GB; add memory before Phase 1)"
  fi
else
  warn "RAM: could not determine"
fi

# --- VT-x (firmware) ---
vtx=$(psh "(Get-CimInstance Win32_Processor).VirtualizationFirmwareEnabled")
if [ "$vtx" = "True" ]; then
  pass "VT-x enabled in firmware"
else
  fail "VT-x DISABLED in firmware — enable VTx/VTd in BIOS (HP: F10). See docs/development-environment.md step 1"
fi

# --- Storage (VM/build volume: prefer D:, fall back to C:) ---
if [ -d /d ]; then
  free_kb=$(df -k /d 2>/dev/null | awk 'NR==2 {print $4}')
  vol="D:"
else
  free_kb=$(df -k /c 2>/dev/null | awk 'NR==2 {print $4}')
  vol="C:"
fi
if [ -n "$free_kb" ]; then
  free_gb=$((free_kb / 1048576))
  if [ "$free_gb" -ge 100 ]; then
    pass "Free space $vol (VM/build volume): ${free_gb} GB (>= 100 GB)"
  elif [ "$free_gb" -ge 40 ]; then
    fail "Free space $vol (VM/build volume): ${free_gb} GB (< 100 GB; free space or attach SSD)"
  else
    fail "Free space $vol (VM/build volume): ${free_gb} GB (critically low)"
  fi
else
  warn "Free space: could not determine"
fi
c_free_kb=$(df -k /c 2>/dev/null | awk 'NR==2 {print $4}')
if [ -n "$c_free_kb" ] && [ $((c_free_kb / 1048576)) -lt 10 ]; then
  warn "C: free space very low ($((c_free_kb / 1048576)) GB) — repo/artifacts should live on D:"
fi

# --- WSL2 ---
# Note: on systems without WSL, wsl.exe -l prints its help text (which contains
# distro names) and exits non-zero — trust the exit code, not the text.
if wsl.exe -l -q >/dev/null 2>&1; then
  wsl_distros=$(wsl.exe -l -q 2>/dev/null | tr -d '\0' | tr -d '\r')
  if printf '%s\n' "$wsl_distros" | grep -q "Debian"; then
    pass "WSL2 with Debian distro detected"
  else
    warn "WSL2 present but no Debian distro (wsl --install -d Debian)"
  fi
else
  fail "WSL2 / Debian not installed — PowerShell (admin): wsl --install -d Debian"
fi

# --- VM tooling ---
vbox=""
if have VBoxManage; then vbox="VBoxManage"
elif [ -x "/c/Program Files/Oracle/VirtualBox/VBoxManage.exe" ]; then vbox="/c/Program Files/Oracle/VirtualBox/VBoxManage.exe"
fi
if [ -n "$vbox" ]; then
  pass "VirtualBox detected"
else
  warn "VirtualBox not found (winget install Oracle.VirtualBox) — needed for E2 boot test"
fi
if have qemu-system-x86_64 || [ -x "/c/Program Files/qemu/qemu-system-x86_64.exe" ]; then
  pass "QEMU detected"
else
  warn "QEMU not found (optional; scripted boot tests)"
fi

# --- Base toolchain ---
for t in git node npm python curl winget; do
  if have "$t"; then pass "tool: $t"; else warn "tool missing: $t"; fi
done

echo "==========================="
if [ "$fails" -eq 0 ]; then
  echo "RESULT: 0 FAIL, $warns WARN — host gate passed."
else
  echo "RESULT: $fails FAIL, $warns WARN — fix FAILs, then re-run."
fi
exit "$fails"
