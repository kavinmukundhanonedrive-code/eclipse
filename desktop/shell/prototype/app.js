'use strict';
/* ============================================================
   ECLIPSE OS — Shell Prototype logic
   Phase 0 design validation. Metrics are simulated; the real
   shell (Qt/QML) will read eclipse-hwd / cgroup telemetry.
   ============================================================ */

const $  = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const REM = () => parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;

/* ---------------- state ---------------- */
const state = {
  z: 40,
  cascade: 0,
  open: new Map(),           // appId -> element
  stats: { cpu: 28, ram: 42, storage: 76, usedGb: 21, totalGb: 79 },
  history: Array.from({ length: 40 }, (_, i) => 26 + Math.sin(i / 4) * 5 + Math.random() * 4),
  powerIdx: 1,
  effects: true,
  accent: '#ffa63d',
  checking: false,
  playing: true,
  notifications: [
    { t: 'Welcome to ECLIPSE', s: 'Shell prototype · Phase 0 design validation', read: false },
    { t: 'Storage notice', s: 'D: volume is the project artifact store (162 GB free)', read: false },
    { t: 'Security', s: 'Gateway policy: L2 actions require explicit approval', read: false }
  ]
};

const POWER_PROFILES = ['Power Saver', 'Balanced', 'Performance'];
const ACCENT_SOFT = {
  '#ffa63d': 'rgba(255,166,61,.14)',
  '#5ad2ff': 'rgba(90,210,255,.14)',
  '#35d07f': 'rgba(53,208,127,.14)'
};

/* ---------------- icons (inline, stroke inherits) ---------------- */
const ICONS = {
  terminal: '<svg viewBox="0 0 24 24"><rect x="3.2" y="4.6" width="17.6" height="14.8" rx="2.4"/><path d="m7.4 9.4 3 2.6-3 2.6M12.8 15h4.2"/></svg>',
  files: '<svg viewBox="0 0 24 24"><path d="M3.5 6.5a1.6 1.6 0 0 1 1.6-1.6h4.2l2 2.2h7.6a1.6 1.6 0 0 1 1.6 1.6v9.2a1.6 1.6 0 0 1-1.6 1.6H5.1a1.6 1.6 0 0 1-1.6-1.6z"/></svg>',
  settings: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M12 3.4v2.2M12 18.4v2.2M3.4 12h2.2M18.4 12h2.2M5.9 5.9l1.6 1.6M16.5 16.5l1.6 1.6M18.1 5.9l-1.6 1.6M7.5 16.5l-1.6 1.6"/></svg>',
  assistant: '<svg viewBox="0 0 24 24"><path d="M12 3.3 13.7 8l4.7 1.7-4.7 1.7L12 16.1l-1.7-4.7L5.6 9.7 10.3 8z"/><path d="M18.6 14.6l.9 2.2 2.2.9-2.2.9-.9 2.2-.9-2.2-2.2-.9 2.2-.9z"/></svg>',
  monitor: '<svg viewBox="0 0 24 24"><path d="M4 19.5V12M9.4 19.5V6.8M14.8 19.5v-8.6M20.2 19.5V4.5" stroke-width="2.2" stroke-linecap="round"/></svg>',
  calculator: '<svg viewBox="0 0 24 24"><rect x="5.2" y="3.4" width="13.6" height="17.2" rx="2.2"/><rect x="7.6" y="6" width="8.8" height="3.4" rx="1"/><path d="M8.4 12.6h.02M12 12.6h.02M15.6 12.6h.02M8.4 15.4h.02M12 15.4h.02M15.6 15.4h.02M8.4 18.2h.02M12 18.2h.02M15.6 18.2h.02" stroke-width="2.1" stroke-linecap="round"/></svg>',
  store: '<svg viewBox="0 0 24 24"><path d="M5.6 8h12.8l1.1 11.4H4.5z"/><path d="M8.9 8a3.1 3.1 0 0 1 6.2 0"/></svg>',
  network: '<svg viewBox="0 0 24 24"><path d="M2.5 8.6a13.4 13.4 0 0 1 19 0M5.8 12.1a8.8 8.8 0 0 1 12.4 0M9.2 15.6a4.2 4.2 0 0 1 5.6 0"/><circle cx="12" cy="18.8" r="1.15" fill="currentColor" stroke="none"/></svg>',
  browser: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.6"/><path d="M3.8 9.2c4 .9 8.6.7 12.6-.9M9.5 3.9c1.9 4.2 3 8.8 2.9 13.4M14.5 3.9c-1.9 4.2-3 8.8-2.9 13.4"/></svg>',
  applications: '<svg viewBox="0 0 24 24"><rect x="3.5" y="3.5" width="7" height="7" rx="1.6"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.6"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.6"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.6"/></svg>',
  trash: '<svg viewBox="0 0 24 24"><path d="M4.8 6.6h14.4M9.4 6.6V4.8h5.2v1.8M6.4 6.6l.9 13h9.4l.9-13"/><path d="M10.2 10.4v6M13.8 10.4v6"/></svg>',
  power: '<svg viewBox="0 0 24 24"><path d="M12 3.4v8.2"/><path d="M6.6 6.5a8 8 0 1 0 10.8 0"/></svg>',
  home: '<svg viewBox="0 0 24 24"><path d="M4.2 11.2 12 4.6l7.8 6.6v8.2h-5.1v-5.6H9.3v5.6H4.2z"/></svg>',
  folder: '<svg viewBox="0 0 24 24"><path d="M3.5 6.5a1.6 1.6 0 0 1 1.6-1.6h4.2l2 2.2h7.6a1.6 1.6 0 0 1 1.6 1.6v9.2a1.6 1.6 0 0 1-1.6 1.6H5.1a1.6 1.6 0 0 1-1.6-1.6z"/></svg>',
  file: '<svg viewBox="0 0 24 24"><path d="M6 3.8h7.4L19 9.4v10.8H6z"/><path d="M13.2 3.9v5.6h5.6"/></svg>',
  lock: '<svg viewBox="0 0 24 24"><rect x="5.4" y="10.4" width="13.2" height="9" rx="2"/><path d="M8.4 10.4V8a3.6 3.6 0 0 1 7.2 0v2.4"/></svg>',
  restart: '<svg viewBox="0 0 24 24"><path d="M20 11.2a8 8 0 1 0-2.3 5.7"/><path d="M20 5.6v5.6h-5.6"/></svg>',
  shutdown: '<svg viewBox="0 0 24 24"><path d="M12 3.4v8.2"/><path d="M6.6 6.5a8 8 0 1 0 10.8 0"/></svg>',
  download: '<svg viewBox="0 0 24 24"><path d="M12 4v10M7.6 10l4.4 4.4L16.4 10M4.6 18.6h14.8"/></svg>',
  image: '<svg viewBox="0 0 24 24"><rect x="3.6" y="5" width="16.8" height="14" rx="2"/><circle cx="9" cy="10" r="1.6"/><path d="m4.8 17 4.6-4.4 3.4 3 2.6-2.4 3.8 3.8"/></svg>',
  music: '<svg viewBox="0 0 24 24"><path d="M9.4 18.2V6.6l8-1.8v11.6"/><circle cx="7.4" cy="18.4" r="2"/><circle cx="15.4" cy="16.6" r="2"/></svg>',
  video: '<svg viewBox="0 0 24 24"><rect x="3.6" y="6" width="12.4" height="12" rx="2"/><path d="m16 10.4 4.4-2.6v8.4L16 13.6z"/></svg>',
  code: '<svg viewBox="0 0 24 24"><path d="m8.6 8.4-4 3.6 4 3.6M15.4 8.4l4 3.6-4 3.6M13.4 5.6l-2.8 12.8"/></svg>'
};

/* ---------------- clock + greeting ---------------- */
function tickClock() {
  const d = new Date();
  const date = new Intl.DateTimeFormat('en-US', { weekday: 'short', month: 'short', day: 'numeric' }).format(d);
  const time = new Intl.DateTimeFormat('en-US', { hour: 'numeric', minute: '2-digit' }).format(d);
  $('#clock').textContent = date + ' · ' + time;
  const h = d.getHours();
  const g = h < 5 ? 'Good Night' : h < 12 ? 'Good Morning' : h < 17 ? 'Good Afternoon' : h < 22 ? 'Good Evening' : 'Good Night';
  $('#greeting').innerHTML = g + ', <span class="accent">User</span>';
}

/* ---------------- toasts + notifications ---------------- */
function toast(title, sub) {
  const el = document.createElement('div');
  el.className = 'toast';
  const t = document.createElement('div'); t.className = 't-title'; t.textContent = title;
  el.appendChild(t);
  if (sub) { const s = document.createElement('div'); s.className = 't-sub'; s.textContent = sub; el.appendChild(s); }
  $('#toasts').appendChild(el);
  setTimeout(() => { el.style.opacity = '0'; el.style.transition = 'opacity .25s'; setTimeout(() => el.remove(), 260); }, 4200);
}

function notify(title, sub) {
  state.notifications.unshift({ t: title, s: sub, read: false });
  renderNotifications();
}

function renderNotifications() {
  const list = $('#notif-list');
  list.innerHTML = '';
  const unread = state.notifications.filter(n => !n.read).length;
  const badge = $('#bell-badge');
  badge.textContent = unread;
  badge.style.display = unread ? 'grid' : 'none';
  state.notifications.forEach(n => {
    const item = document.createElement('div');
    item.className = 'notif-item';
    const dot = document.createElement('span'); dot.className = 'ni-dot'; dot.style.visibility = n.read ? 'hidden' : 'visible';
    const body = document.createElement('div');
    const t = document.createElement('div'); t.textContent = n.t;
    const s = document.createElement('div'); s.className = 'ni-sub'; s.textContent = n.s;
    body.append(t, s); item.append(dot, body); list.appendChild(item);
  });
  if (!state.notifications.length) {
    const e = document.createElement('div'); e.className = 'ni-sub'; e.style.padding = '.4rem .2rem';
    e.textContent = 'No notifications.'; list.appendChild(e);
  }
}

/* ---------------- stats ---------------- */
function updateStats() {
  const s = state.stats;
  s.cpu = clamp(Math.round(24 + Math.random() * 14), 4, 97);
  s.ram = clamp(Math.round(40 + Math.random() * 5), 20, 95);
  state.history.push(s.cpu);
  if (state.history.length > 40) state.history.shift();

  $$('.gauge').forEach(g => {
    const m = g.dataset.metric;
    const v = s[m];
    g.style.setProperty('--p', v);
    g.querySelector('.val').textContent = v + '%';
  });
  const spark = $('#spark');
  if (spark) drawSpark(spark, state.history, '#ff9a45', true);

  const mc = $('#mon-cpu'); if (mc) mc.textContent = s.cpu + '%';
  const mr = $('#mon-ram'); if (mr) mr.textContent = s.ram + '%';
  const ms = $('#mon-storage'); if (ms) ms.textContent = s.storage + '%';
  const sparkC = $('#mon-spark-c'); if (sparkC) drawSpark(sparkC, state.history, '#5aa9ff', true);
  const ramSeries = state.history.map(v => clamp(v * 1.4, 10, 95));
  const sparkR = $('#mon-spark-r'); if (sparkR) drawSpark(sparkR, ramSeries, '#a78bfa', true);
}

function drawSpark(canvas, series, color, fill) {
  const dpr = window.devicePixelRatio || 1;
  const w = canvas.clientWidth, h = canvas.clientHeight;
  if (!w || !h) return;
  canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
  const ctx = canvas.getContext('2d');
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, w, h);
  // normalize to the series' own range so the wave is legible regardless of scale
  const lo = Math.min(...series), hi = Math.max(...series);
  const range = Math.max(hi - lo, 4);
  const px = i => (i / (series.length - 1)) * w;
  const py = v => h - ((v - lo) / range) * h * 0.78 - h * 0.11;
  ctx.beginPath();
  series.forEach((v, i) => { i ? ctx.lineTo(px(i), py(v)) : ctx.moveTo(px(i), py(v)); });
  if (fill) {
    const grad = ctx.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, color + '55'); grad.addColorStop(1, color + '00');
    ctx.lineTo(w, h); ctx.lineTo(0, h); ctx.closePath();
    ctx.fillStyle = grad; ctx.fill();
  }
  ctx.beginPath();
  series.forEach((v, i) => { i ? ctx.lineTo(px(i), py(v)) : ctx.moveTo(px(i), py(v)); });
  ctx.strokeStyle = color; ctx.lineWidth = 1.6; ctx.lineJoin = 'round'; ctx.stroke();
}

/* ---------------- window manager ---------------- */
function bringToFront(win) {
  state.z += 1;
  win.style.zIndex = state.z;
}

function openWindow(id, opts) {
  if (state.open.has(id)) {
    const w = state.open.get(id);
    bringToFront(w);
    return w;
  }
  const rem = REM();
  const wpx = (opts.w || 40) * rem, hpx = (opts.h || 22) * rem;
  const win = document.createElement('div');
  win.className = 'window';
  win.style.width = wpx + 'px';
  win.style.height = hpx + 'px';
  const off = (state.cascade++ % 6) * 1.4 * rem;
  win.style.left = clamp((innerWidth - wpx) / 2 + off - 6 * rem, 8, innerWidth - wpx - 8) + 'px';
  win.style.top = clamp((innerHeight - hpx) / 2 - 3 * rem + off * 0.6, 3.6 * rem, innerHeight - hpx - 8) + 'px';

  const head = document.createElement('div');
  head.className = 'win-head';
  const ico = document.createElement('span');
  ico.className = 'win-ico'; ico.innerHTML = ICONS[opts.icon] || ICONS.applications;
  const title = document.createElement('span');
  title.className = 'win-title'; title.textContent = opts.title;
  const close = document.createElement('button');
  close.className = 'win-close'; close.setAttribute('aria-label', 'Close');
  close.innerHTML = '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18"/></svg>';
  close.addEventListener('click', () => closeWindow(id));
  head.append(ico, title, close);

  const body = document.createElement('div');
  body.className = 'win-body' + (opts.nopad ? ' nopad' : '');

  win.append(head, body);
  $('#windows').appendChild(win);
  win.addEventListener('pointerdown', () => bringToFront(win));
  makeDraggable(win, head);
  state.open.set(id, win);
  bringToFront(win);
  markDockRunning();
  if (opts.build) opts.build(body, win);
  return win;
}

function closeWindow(id) {
  const w = state.open.get(id);
  if (!w) return;
  w.remove();
  state.open.delete(id);
  markDockRunning();
}

function makeDraggable(win, handle) {
  let dragging = false, sx = 0, sy = 0, ox = 0, oy = 0;
  handle.addEventListener('pointerdown', e => {
    if (e.target.closest('.win-close')) return;
    dragging = true; sx = e.clientX; sy = e.clientY;
    const r = win.getBoundingClientRect(); ox = r.left; oy = r.top;
    document.body.classList.add('dragging');
    try { handle.setPointerCapture(e.pointerId); } catch (_) {}
  });
  handle.addEventListener('pointermove', e => {
    if (!dragging) return;
    const nx = ox + e.clientX - sx, ny = oy + e.clientY - sy;
    win.style.left = clamp(nx, -win.offsetWidth + 6 * REM, innerWidth - 6 * REM) + 'px';
    win.style.top = clamp(ny, 0, innerHeight - 3.4 * REM) + 'px';
  });
  const up = () => { dragging = false; document.body.classList.remove('dragging'); };
  handle.addEventListener('pointerup', up);
  handle.addEventListener('pointercancel', up);
}

function markDockRunning() {
  $$('.dock-item').forEach(d => {
    const id = d.dataset.app;
    const pinned = id === 'files' || id === 'terminal';
    d.classList.toggle('running', pinned || state.open.has(id));
  });
}

/* ---------------- apps ---------------- */
function openApp(id) {
  if (id === 'home') { setActiveNav('home'); return; }
  if (id === 'power') { buildPower(); return; }
  const builders = {
    terminal: buildTerminal,
    files: buildFiles,
    settings: buildSettings,
    assistant: buildAssistant,
    monitor: buildMonitor,
    calculator: buildCalculator,
    store: buildStore,
    network: buildNetwork,
    browser: buildBrowser,
    applications: buildApplications,
    trash: buildTrash
  };
  const b = builders[id];
  if (!b) return;
  b();
  setActiveNav(id);
}

function setActiveNav(id) {
  $$('.nav-item').forEach(n => n.classList.toggle('active', n.dataset.app === id));
}

/* --- terminal --- */
function buildTerminal() {
  const win = openWindow('terminal', { title: 'Terminal', icon: 'terminal', w: 46, h: 20, nopad: true, build: (body) => {
    const term = document.createElement('div');
    term.className = 'term';
    body.appendChild(term);

    const print = (text, cls) => {
      const line = document.createElement('div');
      line.className = 'term-line' + (cls ? ' ' + cls : '');
      line.textContent = text;
      term.appendChild(line);
    };
    const printHTML = (html) => {
      const line = document.createElement('div');
      line.className = 'term-line'; line.innerHTML = html;
      term.appendChild(line);
    };

    print('ECLIPSE OS shell prototype — esh 0.1');
    print('Type "help" for commands. This is a design prototype, not the shipped shell.', 'term-dim');
    print('');

    let input;
    const promptLine = () => {
      const row = document.createElement('div');
      row.className = 'term-in';
      const p = document.createElement('span');
      p.className = 'term-line';
      p.innerHTML = '<span class="term-p">user@eclipse</span>:<span class="term-d">~</span>$';
      input = document.createElement('input');
      input.setAttribute('aria-label', 'Terminal input');
      input.spellcheck = false;
      row.append(p, input);
      term.appendChild(row);
      input.focus();
      input.addEventListener('keydown', e => {
        if (e.key !== 'Enter') return;
        const cmd = input.value; input.value = '';
        const frozen = document.createElement('div');
        frozen.className = 'term-line';
        frozen.innerHTML = '<span class="term-p">user@eclipse</span>:<span class="term-d">~</span>$ ' + escapeHTML(cmd);
        row.replaceWith(frozen);
        run(cmd.trim());
        promptLine();
        term.scrollTop = term.scrollHeight;
      });
    };

    const commands = {
      help() {
        print('Available: help, ls, pwd, whoami, uname -a, date, echo, open <app>, neofetch, clear');
        print('Prototype extras: sudo (demonstrates the gateway denial path)');
      },
      ls() { print('Documents  Downloads  Pictures  Projects  Music  Videos  notes.md  welcome.txt'); },
      pwd() { print('/home/user'); },
      whoami() { print('user'); },
      date() { print(new Date().toString()); },
      neofetch() {
        print('ECLIPSE OS 0.1 — Phase 0 shell prototype');
        print('Base: Debian 13 (trixie) [target] · Kernel: 6.12 LTS [target]');
        print('DE: Eclipse Shell (QML [production] / web [prototype])');
        print('Intelligence: local stub — no model loaded');
        print('RAM: 2048 MB profile target · Storage: 21 GB / 79 GB');
      },
      clear() { term.innerHTML = ''; },
      sudo() {
        print('eclipse-gate: denied — privilege escalation requires polkit authentication.', 'term-err');
        print('No AI process or shell runs as root by design (ADR-0004).', 'term-dim');
      }
    };

    function run(cmd) {
      if (!cmd) return;
      const [base, ...rest] = cmd.split(/\s+/);
      if (base === 'echo') { print(rest.join(' ')); return; }
      if (base === 'uname') { print('Linux eclipse 6.12.0-eclipse #1 SMP x86_64 GNU/Linux (target configuration)'); return; }
      if (base === 'open') {
        const app = (rest[0] || '').toLowerCase();
        if (['terminal', 'files', 'settings', 'assistant', 'monitor', 'calculator', 'store', 'network', 'browser', 'applications', 'trash'].includes(app)) {
          openApp(app); print('Opening ' + app + '…');
        } else print('open: unknown app "' + (rest[0] || '') + '"', 'term-err');
        return;
      }
      if (commands[base]) { commands[base](); return; }
      print(base + ': command not found (prototype shell)', 'term-err');
    }

    promptLine();
  } });
  return win;
}

function escapeHTML(s) {
  return s.replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

/* --- files --- */
function buildFiles() {
  openWindow('files', { title: 'Files', icon: 'files', w: 50, h: 23, nopad: true, build: (body) => {
    const FS = {
      '/home/user': { dirs: ['Documents', 'Downloads', 'Pictures', 'Projects', 'Music', 'Videos'], files: ['notes.md', 'welcome.txt'] },
      '/home/user/Documents': { dirs: [], files: ['roadmap.md', 'phase-0-assessment.md', 'hardware-matrix.md'] },
      '/home/user/Downloads': { dirs: [], files: ['debian-13.5-amd64.iso.part', 'llama-model-q4.gguf.part'] },
      '/home/user/Pictures': { dirs: [], files: ['wallpaper-eclipse-mountains.png', 'reference-desktop.png'] },
      '/home/user/Projects': { dirs: ['eclipse'], files: [] },
      '/home/user/Projects/eclipse': { dirs: ['docs', 'desktop', 'intelligence'], files: ['README.md'] },
      '/home/user/Music': { dirs: [], files: ['a-new-horizon.flac'] },
      '/home/user/Videos': { dirs: [], files: [] }
    };
    let cwd = '/home/user';

    const app = document.createElement('div'); app.className = 'files-app';
    const side = document.createElement('div'); side.className = 'fs-side';
    const main = document.createElement('div'); main.className = 'fs-main';
    app.append(side, main); body.appendChild(app);

    const shortcuts = [
      ['Home', '/home/user', ICONS.home],
      ['Documents', '/home/user/Documents', ICONS.file],
      ['Downloads', '/home/user/Downloads', ICONS.download],
      ['Pictures', '/home/user/Pictures', ICONS.image],
      ['Projects', '/home/user/Projects', ICONS.code]
    ];
    shortcuts.forEach(([label, path, icon]) => {
      const b = document.createElement('button');
      b.innerHTML = icon; b.appendChild(document.createTextNode(' ' + label));
      b.addEventListener('click', () => { cwd = path; render(); });
      b.dataset.path = path;
      side.appendChild(b);
    });

    function render() {
      side.querySelectorAll('button').forEach(b => b.classList.toggle('on', b.dataset.path === cwd));
      main.innerHTML = '';
      const crumbs = document.createElement('div');
      crumbs.className = 'fs-crumbs';
      crumbs.innerHTML = cwd.split('/').filter(Boolean).map((p, i, a) => i === a.length - 1 ? '<b>' + p + '</b>' : p).join(' / ');
      main.appendChild(crumbs);

      const data = FS[cwd] || { dirs: [], files: [] };
      if (!data.dirs.length && !data.files.length) {
        const e = document.createElement('div'); e.className = 'empty';
        e.innerHTML = ICONS.folder + '<div>Empty folder (prototype)</div>';
        main.appendChild(e);
        return;
      }
      const grid = document.createElement('div'); grid.className = 'fs-grid';
      data.dirs.forEach(d => {
        const item = document.createElement('div'); item.className = 'fs-item';
        item.innerHTML = ICONS.folder;
        const s = document.createElement('span'); s.textContent = d; item.appendChild(s);
        item.addEventListener('dblclick', () => { cwd = (cwd + '/' + d).replace('//', '/'); render(); });
        item.addEventListener('click', () => {
          const target = (cwd + '/' + d).replace('//', '/');
          if (FS[target]) { cwd = target; render(); }
        });
        grid.appendChild(item);
      });
      data.files.forEach(f => {
        const item = document.createElement('div'); item.className = 'fs-item';
        item.innerHTML = ICONS.file;
        const s = document.createElement('span'); s.textContent = f; item.appendChild(s);
        item.addEventListener('click', () => toast(f, 'Prototype file — preview not wired'));
        grid.appendChild(item);
      });
      main.appendChild(grid);
    }
    render();
  } });
}

/* --- settings --- */
function buildSettings() {
  openWindow('settings', { title: 'Settings', icon: 'settings', w: 46, h: 25, nopad: true, build: (body) => {
    const app = document.createElement('div'); app.className = 'set-app';
    const nav = document.createElement('div'); nav.className = 'set-nav';
    const pane = document.createElement('div'); pane.className = 'set-pane';
    app.append(nav, pane); body.appendChild(app);

    const sections = ['Appearance', 'Power', 'Intelligence', 'About'];
    let current = 'Appearance';
    sections.forEach(s => {
      const b = document.createElement('button'); b.textContent = s;
      b.addEventListener('click', () => { current = s; render(); });
      b.dataset.sec = s; nav.appendChild(b);
    });

    function render() {
      nav.querySelectorAll('button').forEach(b => b.classList.toggle('on', b.dataset.sec === current));
      pane.innerHTML = '';
      const h = document.createElement('div'); h.className = 'set-h'; h.textContent = current; pane.appendChild(h);

      if (current === 'Appearance') {
        const r1 = row('Accent color', 'Used across the shell.');
        const sw = document.createElement('div'); sw.className = 'swatches';
        Object.entries(ACCENT_SOFT).forEach(([hex]) => {
          const c = document.createElement('button'); c.className = 'swatch' + (state.accent === hex ? ' sel' : '');
          c.style.background = hex;
          c.addEventListener('click', () => { setAccent(hex); render(); });
          sw.appendChild(c);
        });
        r1.appendChild(sw); pane.appendChild(r1);

        const r2 = row('Effects', 'Backdrop blur and glow.');
        const tog = document.createElement('button');
        tog.className = 'switch' + (state.effects ? ' on' : '');
        tog.setAttribute('role', 'switch');
        tog.addEventListener('click', () => { setEffects(!state.effects); render(); });
        r2.appendChild(tog); pane.appendChild(r2);

        const r3 = row('Wallpaper', 'Eclipse Over Mountains (default).');
        const b = document.createElement('button'); b.className = 'install'; b.textContent = 'Active';
        r3.appendChild(b); pane.appendChild(r3);
      }

      if (current === 'Power') {
        const r = row('Profile', 'Maps to CPU governor + AI workload policy.');
        const seg = document.createElement('div'); seg.className = 'seg';
        POWER_PROFILES.forEach((p, i) => {
          const b = document.createElement('button'); b.textContent = p;
          b.className = state.powerIdx === i ? 'on' : '';
          b.addEventListener('click', () => { setPowerProfile(i); render(); });
          seg.appendChild(b);
        });
        r.appendChild(seg); pane.appendChild(r);
        pane.appendChild(note('2 GB profile policy: zram 25%, compositor effects off, AI local models unloaded when idle. Cloud AI preferred on Legacy hardware.'));
      }

      if (current === 'Intelligence') {
        const r1 = row('Runtime', 'Router decides per task; offline falls back locally.');
        const seg = document.createElement('div'); seg.className = 'seg';
        ['Cloud', 'Local (tiny)'].forEach((p, i) => {
          const b = document.createElement('button'); b.textContent = p; if (i === 0) b.className = 'on';
          seg.appendChild(b);
        });
        r1.appendChild(seg); pane.appendChild(r1);

        const r2 = row('Approval policy', 'Enforced by eclipse-gate, not the model.');
        const pill = document.createElement('span'); pill.className = 'ok-pill'; pill.textContent = 'L2 requires approval';
        r2.appendChild(pill); pane.appendChild(r2);

        pane.appendChild(note('Prototype assistant is a local stub — no model is called. Production: per-user Rust daemon (intelligenced) + llama.cpp + provider-agnostic cloud adapter, all proposals validated by the gateway.'));
      }

      if (current === 'About') {
        const rows = [
          ['System', 'ECLIPSE OS 0.1'],
          ['Stage', 'Phase 0 · shell prototype'],
          ['Base (target)', 'Debian 13 (trixie)'],
          ['Kernel (target)', 'Linux 6.12 LTS'],
          ['Compositor (target)', 'KWin Wayland + Qt6/QML shell'],
          ['Gateway', 'eclipse-gate (designed, fail-closed)']
        ];
        rows.forEach(([k, v]) => {
          const r = row(k, '');
          const val = document.createElement('span'); val.textContent = v; val.style.color = '#cfcfd6'; val.style.fontSize = '.7rem';
          r.appendChild(val); pane.appendChild(r);
        });
        pane.appendChild(note('This is a UI prototype for design validation. It is not the bootable distribution. Kernel, gateway and intelligence layers are specified in docs/ and will be built after the host hardware gates pass.'));
      }
    }

    function row(label, hintText) {
      const r = document.createElement('div'); r.className = 'row';
      const left = document.createElement('div');
      const t = document.createElement('div'); t.textContent = label;
      const h = document.createElement('span'); h.className = 'hint'; h.textContent = hintText;
      left.append(t, h); r.appendChild(left);
      return r;
    }
    function note(text) {
      const n = document.createElement('div'); n.className = 'note'; n.textContent = text; return n;
    }
    render();
  } });
}

function setAccent(hex) {
  state.accent = hex;
  document.documentElement.style.setProperty('--accent', hex);
  document.documentElement.style.setProperty('--accent-soft', ACCENT_SOFT[hex]);
}

function setEffects(on) {
  state.effects = on;
  document.body.classList.toggle('no-effects', !on);
}

/* --- assistant --- */
function buildAssistant(prefill) {
  let win = state.open.get('assistant');
  if (win) { bringToFront(win); if (prefill) sendAssistant(prefill); return; }
  openWindow('assistant', { title: 'AI Assistant', icon: 'assistant', w: 27, h: 27, nopad: true, build: (body) => {
    const app = document.createElement('div'); app.className = 'chat';
    const log = document.createElement('div'); log.className = 'chat-log'; log.id = 'chat-log';
    const form = document.createElement('form'); form.className = 'chat-form';
    const input = document.createElement('input');
    input.placeholder = 'Ask Eclipse…'; input.setAttribute('aria-label', 'Message the assistant');
    const send = document.createElement('button'); send.type = 'submit'; send.setAttribute('aria-label', 'Send');
    send.innerHTML = '<svg viewBox="0 0 24 24"><path d="M4.5 12h14M13 6.5l5.5 5.5-5.5 5.5"/></svg>';
    form.append(input, send);

    app.appendChild(log);
    const chips = document.createElement('div'); chips.className = 'chips';
    ['System status', 'Open terminal', 'Check for updates', 'What are you?'].forEach(c => {
      const b = document.createElement('button'); b.type = 'button'; b.className = 'chip'; b.textContent = c;
      b.addEventListener('click', () => sendAssistant(c));
      chips.appendChild(b);
    });
    app.appendChild(chips);
    app.appendChild(form);
    body.appendChild(app);

    addBot('Hello! I am the ECLIPSE assistant — a local stub in this prototype, not a model. I can report system status, open apps, check updates, switch power profiles, or demonstrate the approval gate. What do you need?', true);

    form.addEventListener('submit', e => {
      e.preventDefault();
      const v = input.value.trim();
      if (v) { input.value = ''; sendAssistant(v); }
    });
    if (prefill) sendAssistant(prefill);
  } });
}

function appendMsg(kind, text) {
  const log = $('#chat-log');
  if (!log) return null;
  const m = document.createElement('div');
  m.className = 'msg ' + kind;
  const who = document.createElement('div'); who.className = 'who'; who.textContent = kind === 'user' ? 'You' : 'Eclipse';
  const body = document.createElement('div'); body.textContent = text;
  if (kind === 'user') { m.appendChild(body); } else { m.append(who, body); }
  log.appendChild(m);
  log.scrollTop = log.scrollHeight;
  return m;
}

function addBot(text, skipWho) {
  const log = $('#chat-log');
  if (!log) return;
  const m = document.createElement('div'); m.className = 'msg bot';
  if (!skipWho) { const who = document.createElement('div'); who.className = 'who'; who.textContent = 'Eclipse'; m.appendChild(who); }
  const body = document.createElement('div'); body.textContent = text; m.appendChild(body);
  log.appendChild(m); log.scrollTop = log.scrollHeight;
}

function sendAssistant(text) {
  const log = $('#chat-log');
  if (!log) { buildAssistant(text); return; }
  appendMsg('user', text);
  const typing = document.createElement('div'); typing.className = 'typing';
  typing.innerHTML = '<i></i><i></i><i></i>';
  log.appendChild(typing); log.scrollTop = log.scrollHeight;

  setTimeout(() => {
    typing.remove();
    respondAI(text);
  }, 520 + Math.random() * 350);
}

function respondAI(text) {
  const t = text.toLowerCase();
  const s = state.stats;

  if (/(^|\s)(hi|hello|hey)\b/.test(t)) {
    addBot('Hello! System is nominal. I can open apps, report status, check updates, or show how the approval gate works. Try: "open terminal" or "system status".');
    return;
  }
  if (/open\s+(terminal|files|settings|monitor|calculator|store|network|browser|trash|applications)/.test(t)) {
    const m = t.match(/open\s+(terminal|files|settings|monitor|calculator|store|network|browser|trash|applications)/);
    const app = m[1];
    openApp(app);
    addBot('Opening ' + app + '. This is an L0/L1 action — executed directly with an audit entry.');
    return;
  }
  if (/(system|status|stats|memory|cpu|ram|storage)/.test(t)) {
    addBot('Current status (simulated in prototype):\nCPU ' + s.cpu + '% · RAM ' + s.ram + '% · Storage ' + s.storage + '% (' + s.usedGb + ' GB / ' + s.totalGb + ' GB).\nNetwork: Ethernet 1.0 Gbps, connected. All core services nominal.');
    return;
  }
  if (/(update)/.test(t)) {
    addBot('Checking the update channel now. This requires no approval (read-only).');
    checkUpdates();
    return;
  }
  if (/(power|battery|profile)/.test(t)) {
    cyclePower();
    addBot('Power profile set to ' + POWER_PROFILES[state.powerIdx] + '.');
    return;
  }
  if (/(delete|remove|erase|wipe|free space)/.test(t)) {
    addBot('That is a consequential action (L2). Here is the approval request the gateway would raise:');
    const log = $('#chat-log');
    const card = document.createElement('div'); card.className = 'msg bot';
    const ap = document.createElement('div'); ap.className = 'approval';
    const title = document.createElement('div'); title.className = 'a-title'; title.textContent = 'Approval required · L2';
    const body = document.createElement('div'); body.className = 'a-body';
    body.textContent = 'Action: fs.delete\nTarget: /home/user/Downloads (render of intent)\nRisk: derived by eclipse-gate — never trusted from the model.';
    const btns = document.createElement('div'); btns.className = 'btns';
    const ok = document.createElement('button'); ok.className = 'btn-s btn-accept'; ok.textContent = 'Approve';
    const no = document.createElement('button'); no.className = 'btn-s btn-deny'; no.textContent = 'Deny';
    btns.append(ok, no);
    ap.append(title, body, btns);
    const wrap = document.createElement('div'); wrap.className = 'msg bot'; wrap.appendChild(ap);
    log.appendChild(wrap); log.scrollTop = log.scrollHeight;

    ok.addEventListener('click', () => {
      btns.remove();
      title.textContent = 'Approved · demo only';
      body.textContent = 'eclipse-gate would execute the action, write a hash-chained audit entry, and keep a rollback reference. Prototype: nothing was deleted.';
    });
    no.addEventListener('click', () => {
      btns.remove();
      title.textContent = 'Denied';
      body.textContent = 'Cancelled. Nothing changed. The model never had the ability to execute directly.';
    });
    return;
  }
  if (/(who are you|what are you|your name)/.test(t)) {
    addBot('I am the ECLIPSE assistant. In this prototype I am a scripted local stub — no model is loaded and no system action runs without the gateway (which is not yet implemented). Production design: unprivileged Rust daemon, local llama.cpp and cloud backends, everything validated by eclipse-gate.');
    return;
  }
  if (/(help|can you|commands)/.test(t)) {
    addBot('I can: open apps ("open terminal"), report system status, check updates, switch power profiles, and demonstrate L2 approval. Try one of the chips below the input.');
    return;
  }
  addBot('I understand simple commands in prototype mode. Try: "system status", "open terminal", "check for updates", or "delete downloads" to see the approval gate.');
}

/* --- monitor --- */
function buildMonitor() {
  openWindow('monitor', { title: 'System Monitor', icon: 'monitor', w: 42, h: 26, build: (body) => {
    body.innerHTML = '' +
      '<div class="mon-grid">' +
        '<div class="mon-card"><h4>CPU</h4><div class="mon-val" id="mon-cpu">' + state.stats.cpu + '%</div><canvas class="mon-spark" id="mon-spark-c"></canvas></div>' +
        '<div class="mon-card"><h4>Memory</h4><div class="mon-val" id="mon-ram">' + state.stats.ram + '%</div><canvas class="mon-spark" id="mon-spark-r"></canvas></div>' +
        '<div class="mon-card"><h4>Storage</h4><div class="mon-val" id="mon-storage">' + state.stats.storage + '%</div><div class="mon-val" style="font-size:.7rem;color:var(--muted)">' + state.stats.usedGb + ' GB / ' + state.stats.totalGb + ' GB</div></div>' +
        '<div class="mon-card"><h4>Uptime</h4><div class="mon-val">0.1<small> d</small></div><div class="mon-val" style="font-size:.7rem;color:var(--muted)">prototype session</div></div>' +
      '</div>' +
      '<div class="proc-head"><span>Process</span><span>CPU</span><span>RAM</span></div>' +
      '<div id="proc-list"></div>';
    const procs = [
      ['kwin_wayland', '4.2%', '96 MB'],
      ['eclipse-shell', '1.8%', '142 MB'],
      ['eclipse-intelligenced', '0.4%', '0 MB (idle)'],
      ['pipewire', '0.6%', '38 MB'],
      ['NetworkManager', '0.2%', '22 MB'],
      ['systemd', '0.1%', '12 MB']
    ];
    const list = $('#proc-list', body);
    procs.forEach(([n, c, r]) => {
      const d = document.createElement('div'); d.className = 'proc';
      const a = document.createElement('span'); a.textContent = n;
      const b = document.createElement('span'); b.textContent = c;
      const e = document.createElement('span'); e.textContent = r;
      d.append(a, b, e); list.appendChild(d);
    });
    updateStats();
  } });
}

/* --- calculator --- */
function buildCalculator() {
  openWindow('calculator', { title: 'Calculator', icon: 'calculator', w: 17, h: 25, build: (body) => {
    body.innerHTML = '' +
      '<div class="calc">' +
        '<div class="calc-display" id="calc-d">0</div>' +
        '<div class="calc-grid">' +
          '<button class="fn" data-k="C">C</button><button class="fn" data-k="back">⌫</button><button class="fn" data-k="%">%</button><button class="op" data-k="/">÷</button>' +
          '<button data-k="7">7</button><button data-k="8">8</button><button data-k="9">9</button><button class="op" data-k="*">×</button>' +
          '<button data-k="4">4</button><button data-k="5">5</button><button data-k="6">6</button><button class="op" data-k="-">−</button>' +
          '<button data-k="1">1</button><button data-k="2">2</button><button data-k="3">3</button><button class="op" data-k="+">+</button>' +
          '<button data-k="0" style="grid-column:span 2">0</button><button data-k=".">.</button><button class="eq" data-k="=">=</button>' +
        '</div>' +
      '</div>';
    const disp = $('#calc-d', body);
    let expr = '';
    body.querySelectorAll('.calc-grid button').forEach(b => {
      b.addEventListener('click', () => {
        const k = b.dataset.k;
        if (k === 'C') expr = '';
        else if (k === 'back') expr = expr.slice(0, -1);
        else if (k === '=') {
          if (!/^[0-9+\-*/.%() ]+$/.test(expr)) { expr = 'Error'; disp.textContent = expr; return; }
          try {
            const safe = expr.replace(/%/g, '/100');
            const val = Function('"use strict";return (' + safe + ')')();
            expr = String(Math.round(val * 1e10) / 1e10);
          } catch (_) { expr = 'Error'; }
        } else if (k === '%') expr += '/100';
        else expr += k;
        disp.textContent = expr || '0';
      });
    });
  } });
}

/* --- store --- */
function buildStore() {
  openWindow('store', { title: 'Store', icon: 'store', w: 44, h: 23, build: (body) => {
    const apps = [
      ['Dev Studio', 'Editor + terminal + debugger. Phase 4.', 'code', true],
      ['Media Player', 'Plays local audio and video.', 'music', true],
      ['Image Viewer', 'Lightweight, GPU-accelerated.', 'image', true],
      ['Browser', 'Sandboxed browsing (Flatpak).', 'browser', false],
      ['Office Suite', 'Documents and spreadsheets.', 'file', false],
      ['System Monitor', 'Processes, PSI, cgroups.', 'monitor', true]
    ];
    const grid = document.createElement('div'); grid.className = 'store-grid';
    apps.forEach(([name, sub, icon, installed]) => {
      const card = document.createElement('div'); card.className = 'store-card';
      const ic = document.createElement('div'); ic.className = 'store-ico'; ic.innerHTML = ICONS[icon] || ICONS.applications;
      const n = document.createElement('div'); n.className = 'store-name'; n.textContent = name;
      const s = document.createElement('div'); s.className = 'store-sub'; s.textContent = sub;
      const b = document.createElement('button'); b.className = 'install';
      b.textContent = installed ? 'Installed' : 'Install';
      if (!installed) b.addEventListener('click', () => {
        toast('Approval required', 'Installing "' + name + '" is an L2 action. Prototype: nothing installed.');
      });
      card.append(ic, n, s, b); grid.appendChild(card);
    });
    body.appendChild(grid);
  } });
}

/* --- network --- */
function buildNetwork() {
  openWindow('network', { title: 'Network', icon: 'network', w: 27, h: 16, build: (body) => {
    body.innerHTML = '' +
      '<div class="net-rows">' +
        '<div class="net-row"><span class="k">Ethernet</span><span class="v">1.0 Gbps · <span class="ok-pill">Connected</span></span></div>' +
        '<div class="net-row"><span class="k">IPv4 address</span><span class="v">192.168.1.42</span></div>' +
        '<div class="net-row"><span class="k">Gateway</span><span class="v">192.168.1.1</span></div>' +
        '<div class="net-row"><span class="k">DNS</span><span class="v">1.1.1.1 · 9.9.9.9</span></div>' +
        '<div class="net-row"><span class="k">Wi-Fi</span><span class="v" style="color:var(--muted)">Off</span></div>' +
        '<div class="net-row"><span class="k">Firewall</span><span class="v">Default deny inbound · <span class="ok-pill">Enabled</span></span></div>' +
      '</div>' +
      '<div class="note" style="margin-top:.7rem">Simulated values. Production: NetworkManager over D-Bus; connection changes are L2/L3 in the gateway.</div>';
  } });
}

/* --- browser --- */
function buildBrowser() {
  openWindow('browser', { title: 'Browser', icon: 'browser', w: 46, h: 25, nopad: true, build: (body) => {
    const app = document.createElement('div'); app.className = 'browser-app';
    const bar = document.createElement('div'); bar.className = 'urlbar';
    const input = document.createElement('input'); input.value = 'https://eclipse.local';
    bar.appendChild(input); app.appendChild(bar);
    const page = document.createElement('div'); page.className = 'b-page';
    page.innerHTML = '<div class="b-logo">ECLIPSE</div><div>Sandboxed browser window (prototype).<br>Production build uses a Flatpak browser with no host access by default.</div>';
    app.appendChild(page); body.appendChild(app);
  } });
}

/* --- applications --- */
function buildApplications() {
  const catalog = [
    ['Terminal', 'terminal'], ['Files', 'files'], ['Settings', 'settings'], ['AI Assistant', 'assistant'],
    ['System Monitor', 'monitor'], ['Calculator', 'calculator'], ['Store', 'store'], ['Network', 'network'],
    ['Browser', 'browser'], ['Trash', 'trash']
  ];
  openWindow('applications', { title: 'Applications', icon: 'applications', w: 40, h: 22, build: (body) => {
    const grid = document.createElement('div'); grid.className = 'apps-grid';
    catalog.forEach(([name, id]) => {
      const b = document.createElement('button'); b.className = 'app-card';
      b.innerHTML = ICONS[id] || ICONS.applications;
      const s = document.createElement('span'); s.textContent = name; b.appendChild(s);
      b.addEventListener('click', () => openApp(id));
      grid.appendChild(b);
    });
    body.appendChild(grid);
  } });
}

/* --- trash --- */
function buildTrash() {
  openWindow('trash', { title: 'Trash', icon: 'trash', w: 30, h: 15, build: (body) => {
    body.innerHTML = '<div class="empty">' + ICONS.trash + '<div>Trash is empty.<br><span style="font-size:.66rem">Permanent deletion is an L2 action in the gateway.</span></div></div>';
  } });
}

/* --- power dialog --- */
function buildPower() {
  openWindow('power', { title: 'Power', icon: 'power', w: 21, h: 15, build: (body) => {
    const wrap = document.createElement('div'); wrap.className = 'pw-btns';
    [['Lock Screen', ICONS.lock, 'Session lock'], ['Restart', ICONS.restart, 'Restart the system'], ['Shut Down', ICONS.shutdown, 'Power off']].forEach(([label, icon, sub]) => {
      const b = document.createElement('button');
      b.innerHTML = icon;
      const d = document.createElement('div');
      const t = document.createElement('div'); t.textContent = label;
      const s = document.createElement('div'); s.style.fontSize = '.62rem'; s.style.color = 'var(--muted)'; s.textContent = sub;
      d.append(t, s); b.appendChild(d);
      b.addEventListener('click', () => toast(label, 'Prototype — power actions are disabled. In production this is an L3 action via polkit.'));
      wrap.appendChild(b);
    });
    body.appendChild(wrap);
    const w = document.createElement('div'); w.className = 'pw-warn';
    w.textContent = 'Consequential actions are mediated by eclipse-gate: authentication + typed confirmation. The model cannot trigger these.';
    body.appendChild(w);
  } });
}

/* ---------------- actions ---------------- */
function checkUpdates() {
  if (state.checking) return;
  state.checking = true;
  toast('Checking for updates…', 'Contacting the signed update channel');
  setTimeout(() => {
    state.checking = false;
    toast('System up to date', 'AI systems are running smoothly.');
    notify('Updates', 'No updates available. System is current.');
  }, 1900);
}

function cyclePower() {
  state.powerIdx = (state.powerIdx + 1) % POWER_PROFILES.length;
  const label = $('#power-profile-label');
  if (label) label.textContent = 'Power: ' + POWER_PROFILES[state.powerIdx];
  toast('Power profile', POWER_PROFILES[state.powerIdx] + ' — applied (prototype).');
}

/* ---------------- search ---------------- */
const SEARCH_ITEMS = [
  ['Terminal', 'terminal'], ['Files', 'files'], ['Settings', 'settings'], ['AI Assistant', 'assistant'],
  ['System Monitor', 'monitor'], ['Calculator', 'calculator'], ['Store', 'store'], ['Network', 'network'],
  ['Browser', 'browser'], ['Applications', 'applications'], ['Trash', 'trash'],
  ['Check for updates', 'updates'], ['Power profile', 'powerprofile'], ['Power', 'power']
];

function setupSearch() {
  const input = $('#search-input');
  const results = $('#search-results');
  const openResults = (q) => {
    const query = q.trim().toLowerCase();
    results.innerHTML = '';
    const items = query
      ? SEARCH_ITEMS.filter(([label]) => label.toLowerCase().includes(query))
      : SEARCH_ITEMS.slice(0, 8);
    if (!items.length) {
      const row = document.createElement('button');
      row.className = 'sr-item';
      row.innerHTML = ICONS.assistant;
      const t = document.createElement('span'); t.textContent = 'Ask Eclipse: "' + q.trim() + '"';
      row.appendChild(t);
      row.addEventListener('click', () => { results.classList.add('hidden'); openAppAssistantAsk(q.trim()); });
      results.appendChild(row);
    } else {
      items.slice(0, 8).forEach(([label, id]) => {
        const row = document.createElement('button');
        row.className = 'sr-item';
        row.innerHTML = ICONS[id] || ICONS.applications;
        const t = document.createElement('span'); t.textContent = label;
        row.appendChild(t);
        row.addEventListener('click', () => {
          results.classList.add('hidden');
          if (id === 'updates') checkUpdates();
          else if (id === 'powerprofile') cyclePower();
          else openApp(id);
        });
        results.appendChild(row);
      });
    }
    results.classList.toggle('hidden', !q && document.activeElement !== input);
  };

  input.addEventListener('focus', () => openResults(input.value));
  input.addEventListener('input', () => { if (input.value.trim()) openResults(input.value); else results.classList.add('hidden'); });
  input.addEventListener('keydown', e => {
    if (e.key === 'Enter') {
      const q = input.value.trim();
      if (!q) return;
      const m = SEARCH_ITEMS.find(([label]) => label.toLowerCase() === q.toLowerCase());
      results.classList.add('hidden');
      if (m) {
        if (m[1] === 'updates') checkUpdates();
        else openApp(m[1]);
      } else openAppAssistantAsk(q);
    }
    if (e.key === 'Escape') results.classList.add('hidden');
  });
  $('#search-go').addEventListener('click', () => {
    const q = input.value.trim();
    if (q) { results.classList.add('hidden'); openAppAssistantAsk(q); }
    else input.focus();
  });
  document.addEventListener('click', e => {
    if (!$('#searchbar').contains(e.target)) results.classList.add('hidden');
  });
}

function openAppAssistantAsk(q) {
  buildAssistant(q);
}

/* ---------------- wiring ---------------- */
function setupGlobalClicks() {
  document.addEventListener('click', e => {
    const appEl = e.target.closest('[data-app]');
    if (appEl) { openApp(appEl.dataset.app); return; }
  });

  $('#qa-seeall').addEventListener('click', () => openApp('applications'));
  $('#tile-updates').addEventListener('click', checkUpdates);
  $('#tile-power').addEventListener('click', cyclePower);

  $('#ai-bubble-form').addEventListener('submit', e => {
    e.preventDefault();
    const f = $('#ai-bubble-field');
    const q = f.value.trim();
    if (!q) return;
    f.value = '';
    buildAssistant(q);
  });

  $('#toast-dismiss').addEventListener('click', () => {
    const t = $('#uptodate-toast');
    t.style.opacity = '0'; t.style.transition = 'opacity .2s';
    setTimeout(() => t.remove(), 220);
  });

  // play toggle
  $('#btn-play').addEventListener('click', () => {
    state.playing = !state.playing;
    const icon = $('#play-icon');
    icon.innerHTML = state.playing
      ? '<path d="M7.4 5.6h3.2v12.8H7.4zM13.4 5.6h3.2v12.8h-3.2z" fill="currentColor" stroke="none"/>'
      : '<path d="M8 5.4v13.2L19 12z" fill="currentColor" stroke="none"/>';
  });
  $('#btn-prev').addEventListener('click', () => toast('Previous track', 'Prototype media controls'));
  $('#btn-next').addEventListener('click', () => toast('Next track', 'Prototype media controls'));

  // tray
  $('#tray-wifi').addEventListener('click', () => openApp('network'));
  $('#tray-volume').addEventListener('click', () => toast('Volume', 'Output: Line Out · 42% (prototype)'));
  $('#tray-battery').addEventListener('click', () => toast('Power', 'AC connected · Power profile: ' + POWER_PROFILES[state.powerIdx]));

  const bell = $('#tray-bell');
  const panel = $('#notif-panel');
  bell.addEventListener('click', e => {
    e.stopPropagation();
    panel.classList.toggle('hidden');
    if (!panel.classList.contains('hidden')) {
      state.notifications.forEach(n => n.read = true);
      renderNotifications();
    }
  });
  panel.addEventListener('click', e => e.stopPropagation());
  $('#notif-clear').addEventListener('click', () => { state.notifications = []; renderNotifications(); });
  document.addEventListener('click', () => panel.classList.add('hidden'));

  document.addEventListener('keydown', e => {
    if (e.key === 'Escape') {
      const wins = [...state.open.entries()].sort((a, b) => (b[1].style.zIndex || 0) - (a[1].style.zIndex || 0));
      if (wins.length) closeWindow(wins[0][0]);
    }
    if (e.key === ' ' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      buildAssistant();
    }
  });
}

/* ---------------- boot ---------------- */
function boot() {
  tickClock();
  setInterval(tickClock, 1000);
  renderNotifications();
  setupSearch();
  setupGlobalClicks();
  markDockRunning();
  updateStats();
  setInterval(updateStats, 2200);
  setTimeout(() => {
    const t = $('#uptodate-toast');
    if (t) t.style.opacity = '1';
  }, 300);
  window.addEventListener('resize', () => { const spark = $('#spark'); if (spark) drawSpark(spark, state.history, '#ff9a45', true); });
  // demo hook: index.html#terminal,assistant,settings opens those apps;
  // index.html?ask=delete%20downloads seeds an assistant prompt (screenshots/rehearsal)
  const demo = location.hash.replace('#', '');
  if (demo) demo.split(',').filter(Boolean).forEach(id => openApp(id.trim()));
  const ask = new URLSearchParams(location.search).get('ask');
  if (ask) { openApp('assistant'); setTimeout(() => sendAssistant(ask), 600); }
  console.info('[ECLIPSE] Shell prototype ready (Phase 0). Metrics simulated.');
}

document.addEventListener('DOMContentLoaded', boot);
