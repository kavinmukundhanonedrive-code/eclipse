# ECLIPSE Shell Prototype — Demo Runbook

Web prototype of the ECLIPSE desktop shell, built as the visual/interaction spec for the
production Qt6/QML shell (ADR-0002). It is **not** the shipped shell and calls no model.

## 0. Start

From the repo root, either:

- double-click `desktop/shell/prototype/index.html`, or
- serve it (recommended, enables all URL hooks):

```
cd desktop/shell/prototype
python -m http.server 8123
```

Then open `http://127.0.0.1:8123/`.

## 1. Walkthrough (rehearse in this order)

| # | Do | Expect |
|---|---|---|
| 1 | Load the home screen | Wallpaper, greeting, search, 6 quick-action tiles, 3 gauges + sparkline, dock, AI bubble, "System up to date" toast |
| 2 | Click **Terminal** tile | Window opens; try `help`, `ls`, `neofetch`, `open files`, `sudo ls` (gate denial) |
| 3 | Press **Esc** | Top window closes; dock dot stays for pinned apps |
| 4 | Type in the **search bar** | Live results ("monitor" → System Monitor); Enter opens it |
| 5 | Ask the AI bubble: `system status` | Bot reports sim CPU/RAM/storage (labeled simulated) |
| 6 | Ask: `delete downloads` | **L2 approval card** with Approve/Deny — the key differentiator |
| 7 | Ask: `open settings` → accent swatches | Live theming, reduce-effects toggle |
| 8 | Click **Check Updates** tile | Toasts progress → "System up to date" |
| 9 | Click **Power** / power tile thrice | Balanced → Performance → Power Saver cycle |
| 10 | Bell icon bottom-right | Notification panel; "Clear" empties it |

## 2. Shortcuts for rehearsal/screenshots

- `index.html#terminal,assistant` — open those apps on load (comma-separated ids:
  `terminal files settings assistant monitor calculator store network browser applications trash power`)
- `index.html?ask=delete%20downloads` — seed an assistant prompt (opens the assistant and sends it)

## 3. Capture (headless Chrome)

```
"C:\Program Files\Google\Chrome\Application\chrome.exe" --headless=new --disable-gpu ^
  --hide-scrollbars --force-prefers-reduced-motion ^
  --user-data-dir=D:/ECLIPSE/cache/chrome-shot --window-size=2560,1080 ^
  --virtual-time-budget=8000 --screenshot=shot.png "http://127.0.0.1:8123/?ask=delete%20downloads"
```

`--force-prefers-reduced-motion` matters: under `--virtual-time-budget` the window
entry animation does not advance, leaving windows at opacity 0. The prototype honors
`prefers-reduced-motion` (also a real accessibility behavior in production).

## 4. Known limits (say these out loud in a demo)

- All metrics, notifications, and file contents are **simulated**; no OS calls.
- The AI is a **scripted local stub** — no model is loaded or called.
- No real gateway: Approve/Deny only updates the card. Production path is
  `eclipse-gate` + hash-chained audit (ADR-0004), not yet implemented.
- This is a design-validation artifact; the QML port starts after the Phase 1 image gate.

## 5. If something breaks

- Blank page → check DevTools console; prototype logs one info line on boot.
- No windows in a headless screenshot → add `--force-prefers-reduced-motion` (see §3).
- Port busy → `python -m http.server 8124` and adjust the URL.
