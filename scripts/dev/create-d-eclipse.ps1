# One-time elevated setup: create ECLIPSE project root on D: with user write access.
# Invoked via: Start-Process powershell -Verb RunAs -File this-script.ps1
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory 'D:\ECLIPSE' -Force | Out-Null
icacls 'D:\ECLIPSE' /grant "$($env:USERNAME):(OI)(CI)M" | Out-Null
New-Item -ItemType Directory 'D:\ECLIPSE\vms','D:\ECLIPSE\images','D:\ECLIPSE\cache' -Force | Out-Null
'OK' | Out-File 'D:\ECLIPSE\.setup-ok' -Encoding ascii
