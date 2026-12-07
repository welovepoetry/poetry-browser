/* ============================================================
   Poetry — chrome controller
   Talks to the Rust core through one token-protected command.
   Runs as a fully interactive mock when opened in a plain browser.
   ============================================================ */
(function () {
  'use strict';

  var TAURI = window.__TAURI__ || null;
  var LIVE = !!(TAURI && TAURI.core && typeof TAURI.core.invoke === 'function');
  var TOKEN = window.__POETRY_TOKEN__ || '';
  var APP_VERSION = window.__POETRY_VERSION__ || '0.1.0-beta.1';

  var $ = function (sel, root) { return (root || document).querySelector(sel); };
  var $$ = function (sel, root) { return Array.prototype.slice.call((root || document).querySelectorAll(sel)); };

  var ESC = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
  function esc(value) {
    return String(value == null ? '' : value).replace(/[&<>"']/g, function (c) { return ESC[c]; });
  }
  function cap(value) { return String(value || '').charAt(0).toUpperCase() + String(value || '').slice(1); }
  function fmtNum(value) {
    var n = Number(value) || 0;
    if (n >= 1000000) return (n / 1000000).toFixed(n >= 10000000 ? 0 : 1).replace(/\.0$/, '') + 'm';
    if (n >= 1000) return (n / 1000).toFixed(n >= 10000 ? 0 : 1).replace(/\.0$/, '') + 'k';
    return String(n);
  }
  function hostOf(url) {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch (e) { return ''; }
  }
  function safeUrl(url) {
    return /^https?:\/\//i.test(String(url || '')) ? String(url) : '';
  }
  function initials(text) {
    var words = String(text || 'P').replace(/[^\w\s.-]/g, ' ').trim().split(/[\s.-]+/).filter(Boolean);
    if (!words.length) return 'P';
    if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
    return (words[0][0] + words[1][0]).toUpperCase();
  }
  function errorText(err) {
    var text = err && err.message ? err.message : String(err || 'Something went wrong.');
    return text.replace(/^Error:\s*/, '');
  }
  function basename(path) {
    var bits = String(path || '').split(/[\\/]/);
    return bits[bits.length - 1] || path;
  }
  function hexOk(value) {
    return /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(String(value || ''));
  }
  function timeAgo(ms) {
    var diff = Date.now() - Number(ms || 0);
    if (!ms) return '';
    if (diff < 45000) return 'just now';
    if (diff < 3600000) return Math.round(diff / 60000) + 'm';
    if (diff < 86400000) return Math.round(diff / 3600000) + 'h';
    if (diff < 604800000) return Math.round(diff / 86400000) + 'd';
    try { return new Date(ms).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }); } catch (e) { return ''; }
  }
  function dayLabel(ms) {
    var date = new Date(ms);
    var now = new Date();
    var start = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    var stamp = new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
    if (stamp === start) return 'Today';
    if (stamp === start - 86400000) return 'Yesterday';
    try { return date.toLocaleDateString(undefined, { weekday: 'short', month: 'short', day: 'numeric' }); } catch (e) { return ''; }
  }
  function formatTime(ms) {
    try { return new Date(ms).toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }); } catch (e) { return ''; }
  }

  /* ---------- Icons ---------- */

  var ICONS = {
    dot: '<circle cx="12" cy="12" r="2"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    minus: '<path d="M5 12h14"/>',
    close: '<path d="M6 6l12 12M18 6 6 18"/>',
    back: '<path d="M19 12H5m6-7-7 7 7 7"/>',
    forward: '<path d="M5 12h14m-6-7 7 7-7 7"/>',
    reload: '<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>',
    search: '<circle cx="11" cy="11" r="7"/><path d="m16.5 16.5 4 4"/>',
    shield: '<path d="M12 3 20 6v6c0 5-3.5 8.2-8 9-4.5-.8-8-4-8-9V6l8-3Z"/><path d="m8.7 12 2.2 2.2 4.4-4.6"/>',
    lock: '<rect x="5" y="10" width="14" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
    key: '<circle cx="9" cy="9" r="4"/><path d="m12 12 7 7m-3-3 2-2m-4-2 2-2"/>',
    globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 3 2.5 15 0 18M12 3c-2.5 3-2.5 15 0 18"/>',
    star: '<path d="m12 3.6 2.6 5.3 5.8.9-4.2 4.1 1 5.8-5.2-2.8-5.2 2.8 1-5.8-4.2-4.1 5.8-.9L12 3.6Z"/>',
    menu: '<path d="M4 7h16M4 12h16M4 17h16"/>',
    history: '<path d="M3 12a9 9 0 1 0 3-6.7M3 4v5h5"/><path d="M12 8v4l3 2"/>',
    bookmark: '<path d="M6 4h12v17l-6-4-6 4V4Z"/>',
    grid: '<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><path d="M16.5 13v7M13 16.5h7"/>',
    palette: '<circle cx="12" cy="12" r="9"/><circle cx="9" cy="9" r=".9"/><circle cx="15" cy="9" r=".9"/><circle cx="9.5" cy="14.5" r=".9"/><path d="M12 21a3 3 0 0 1 0-6h1.4a1.6 1.6 0 0 0 0-3.2H12"/>',
    wallpaper: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2"/><path d="m4 18 5-5 4 4 3-3 4 4"/>',
    sparkle: '<path d="m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3Z"/><path d="M19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9L19 15Z"/>',
    gauge: '<path d="M4 18a8 8 0 1 1 16 0"/><path d="m12 14 4-4"/><circle cx="12" cy="18" r="1"/>',
    privacy: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 10h18M8 15h.01M12 15h.01"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
    copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5h10"/>',
    trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
    edit: '<path d="m4 20 4-1 11-11-3-3L5 16l-1 4Z"/>',
    eye: '<path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6S2 12 2 12Z"/><circle cx="12" cy="12" r="2.6"/>',
    wand: '<path d="M15 3v2M15 9V7M11 5H9M21 5h-2M18 2l-1.3 1.3M18 8l-1.3-1.3M13 10l7 7-2 2-7-7"/><path d="m4 20 6-6"/>',
    check: '<path d="m5 13 4 4L19 7"/>',
    chevron: '<path d="m9 6 6 6-6 6"/>',
    folder: '<path d="M3 7h6l2 2h10v10H3V7Z"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    quote: '<path d="M7 7h4v4c0 3-2 5-4 5M15 7h4v4c0 3-2 5-4 5"/>',
    play: '<path d="M8 5v14l11-7-11-7Z"/>',
    pause: '<path d="M8 5v14M16 5v14"/>',
    download: '<path d="M12 4v11m-4-4 4 4 4-4"/><path d="M5 19h14"/>',
    list: '<path d="M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01"/>',
    sliders: '<path d="M4 7h5M15 7h5M4 17h9M19 17h1"/><circle cx="12" cy="7" r="2.4"/><circle cx="15" cy="17" r="2.4"/>',
    user: '<circle cx="12" cy="8" r="4"/><path d="M4 21c1.2-4 4-6 8-6s6.8 2 8 6"/>',
    external: '<path d="M14 5h5v5M19 5l-8 8"/><path d="M19 14v5H5V5h5"/>',
    reset: '<path d="M4 4v6h6"/><path d="M4 10a8 8 0 1 1 2.3 6.7"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
    moon: '<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4 7 7 0 0 0 20 14.5Z"/>',
    window: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18M7 6.5h.01M10 6.5h.01"/>'
  };

  function icon(name, cls) {
    return '<svg class="' + (cls || '') + '" viewBox="0 0 24 24" aria-hidden="true">' + (ICONS[name] || ICONS.dot) + '</svg>';
  }

  /* ---------- Colour combinations (all built on #540569) ---------- */

  var RAW_COMBOS = [
    ['royal-violet', 'Royal Violet', '#540569', '#b56bff', '#f0abfc', '#08050e', '#120b1c'],
    ['plum-noir', 'Plum Noir', '#540569', '#8b5cf6', '#e879f9', '#05030a', '#100718'],
    ['amethyst-ink', 'Amethyst Ink', '#540569', '#a78bfa', '#f5d0fe', '#0a0612', '#140a20'],
    ['grape-soda', 'Grape Soda', '#540569', '#c084fc', '#fbcfe8', '#0d0714', '#180b22'],
    ['midnight-orchid', 'Midnight Orchid', '#540569', '#7c3aed', '#f0abfc', '#06040d', '#11081a'],
    ['velvet-dusk', 'Velvet Dusk', '#540569', '#d946ef', '#fda4af', '#0b0510', '#170a1c'],
    ['iris-noir', 'Iris Noir', '#540569', '#818cf8', '#c7d2fe', '#07060f', '#100f1e'],
    ['wine-shadow', 'Wine Shadow', '#540569', '#be123c', '#fda4af', '#0a0409', '#14060d'],
    ['ultraviolet', 'Ultraviolet', '#540569', '#7c3aed', '#22d3ee', '#06030c', '#0c0818'],
    ['dusk-magenta', 'Dusk Magenta', '#540569', '#db2777', '#f9a8d4', '#090409', '#130610'],
    ['blackberry', 'Blackberry', '#540569', '#6d28d9', '#c4b5fd', '#050308', '#0e0716'],
    ['lavender-smoke', 'Lavender Smoke', '#540569', '#c4b5fd', '#ede9fe', '#0c0912', '#151020'],
    ['emperor', 'Emperor', '#540569', '#b45309', '#fcd34d', '#0a0607', '#150c09'],
    ['poison-orchid', 'Poison Orchid', '#540569', '#16a34a', '#86efac', '#040a07', '#08130c'],
    ['deep-plum', 'Deep Plum', '#540569', '#9f1239', '#fecdd3', '#080306', '#12050a'],
    ['violet-hour', 'Violet Hour', '#540569', '#6366f1', '#a5b4fc', '#06060f', '#0e0f1e'],
    ['mulberry', 'Mulberry', '#540569', '#a21caf', '#f0abfc', '#0a050d', '#14081a'],
    ['nightshade', 'Nightshade', '#540569', '#4c1d95', '#a78bfa', '#040308', '#0c0716'],
    ['orchid-ember', 'Orchid Ember', '#540569', '#ea580c', '#fdba74', '#0b0505', '#160a06'],
    ['electric-grape', 'Electric Grape', '#540569', '#a855f7', '#22d3ee', '#05030c', '#0e0718'],
    ['smoked-lilac', 'Smoked Lilac', '#540569', '#a78bfa', '#e9d5ff', '#0b0910', '#14101e'],
    ['burgundy-ink', 'Burgundy Ink', '#540569', '#881337', '#fda4af', '#070305', '#11060a'],
    ['cosmic-violet', 'Cosmic Violet', '#540569', '#8b5cf6', '#38bdf8', '#05040e', '#0c0a1c'],
    ['twilight-plum', 'Twilight Plum', '#540569', '#f472b6', '#fbcfe8', '#08040b', '#120711'],
    ['amaranth', 'Amaranth', '#540569', '#e11d48', '#fecdd3', '#0a0308', '#14060a'],
    ['obsidian-violet', 'Obsidian Violet', '#540569', '#6d28d9', '#a78bfa', '#020103', '#0a0610'],
    ['orchid-frost', 'Orchid Frost', '#540569', '#38bdf8', '#bae6fd', '#04070d', '#08121a'],
    ['regal', 'Regal', '#540569', '#ca8a04', '#fde68a', '#090705', '#141007'],
    ['violet-forest', 'Violet Forest', '#540569', '#15803d', '#bbf7d0', '#030906', '#06130c'],
    ['plum-ember', 'Plum Ember', '#540569', '#c2410c', '#fed7aa', '#080403', '#140907'],
    ['moonlit-grape', 'Moonlit Grape', '#540569', '#818cf8', '#e0e7ff', '#05060e', '#0d1020'],
    ['royal-rose', 'Royal Rose', '#540569', '#be185d', '#fbcfe8', '#0a0409', '#140710'],
    ['ink-lavender', 'Ink Lavender', '#540569', '#8b5cf6', '#ddd6fe', '#06050b', '#110c1c'],
    ['violetta', 'Violetta', '#540569', '#7e22ce', '#f0abfc', '#07040c', '#120818'],
    ['only-540569', 'Only 540569', '#540569', '#540569', '#f0abfc', '#06030a', '#0f0516'],
    ['deep-current', 'Deep Current', '#540569', '#0f766e', '#99f6e4', '#030908', '#071310'],
    ['dusk-gold', 'Dusk Gold', '#540569', '#b45309', '#fde68a', '#080605', '#130f08'],
    ['thistle', 'Thistle', '#540569', '#a78bfa', '#f5f3ff', '#0a0810', '#120f1c'],
    ['sangria', 'Sangria', '#540569', '#9f1239', '#fb7185', '#090305', '#13060a'],
    ['cobalt-plum', 'Cobalt Plum', '#540569', '#2563eb', '#93c5fd', '#04060e', '#080f1c'],
    ['ash-violet', 'Ash Violet', '#540569', '#78716c', '#d6d3d1', '#080707', '#121010'],
    ['neon-nightshade', 'Neon Nightshade', '#540569', '#a3e635', '#ecfccb', '#04070a', '#08110a'],
    ['plum-sorbet', 'Plum Sorbet', '#540569', '#fb7185', '#fecdd3', '#0b0508', '#160a10'],
    ['royal-teal', 'Royal Teal', '#540569', '#14b8a6', '#99f6e4', '#040a0a', '#081416'],
    ['crown', 'Crown', '#540569', '#eab308', '#fef08a', '#0a0804', '#141006'],
    ['widow', 'Widow', '#540569', '#52525b', '#a1a1aa', '#050506', '#0d0d10'],
    ['orchid-sky', 'Orchid Sky', '#540569', '#0ea5e9', '#bae6fd', '#04070c', '#08121c'],
    ['grand-violet', 'Grand Violet', '#540569', '#9333ea', '#e9d5ff', '#07040b', '#110716']
  ];

  var COMBOS = RAW_COMBOS.map(function (row) {
    return { id: row[0], name: row[1], c1: row[2], c2: row[3], c3: row[4], bg: row[5], bg2: row[6] };
  });
  var DEFAULT_COMBO = COMBOS[0];

  /* ---------- Static copy ---------- */

  var MODES = [
    { id: 'lightweight', name: 'Lightweight', glyph: '≡', desc: 'Background tabs sleep, video wallpapers pause, decorative motion stops. Best on battery.' },
    { id: 'normal', name: 'Normal', glyph: '●', desc: 'Live tabs, a moving wallpaper, full shields. The everyday balance.' },
    { id: 'speed', name: 'Speed', glyph: '▶', desc: 'Warms links as you hover and keeps pages hot. Fastest navigation, highest memory use.' }
  ];

  var QUOTES = [
    { text: 'The mind is its own place, and in itself can make a Heaven of Hell.', author: 'John Milton' },
    { text: 'I am the master of my fate, I am the captain of my soul.', author: 'W. E. Henley' },
    { text: 'Hope is the thing with feathers that perches in the soul.', author: 'Emily Dickinson' },
    { text: 'Do I dare disturb the universe?', author: 'T. S. Eliot' },
    { text: 'We are such stuff as dreams are made on.', author: 'William Shakespeare' },
    { text: 'Beauty is truth, truth beauty, — that is all ye know on earth.', author: 'John Keats' },
    { text: 'I dwell in possibility — a fairer house than prose.', author: 'Emily Dickinson' }
  ];

  var ENGINES = [
    ['https://search.brave.com/search?q=%s', 'Brave Search'],
    ['https://duckduckgo.com/?q=%s', 'DuckDuckGo'],
    ['https://www.startpage.com/sp/search?query=%s', 'Startpage'],
    ['https://www.google.com/search?q=%s', 'Google'],
    ['https://en.wikipedia.org/w/index.php?search=%s', 'Wikipedia']
  ];

  var DEFAULT_SITES = [
    { host: 'search.brave.com', url: 'https://search.brave.com/' },
    { host: 'github.com', url: 'https://github.com/' },
    { host: 'gmail.com', url: 'https://mail.google.com/' },
    { host: 'youtube.com', url: 'https://www.youtube.com/' },
    { host: 'wikipedia.org', url: 'https://en.wikipedia.org/' },
    { host: 'reddit.com', url: 'https://www.reddit.com/' }
  ];
  var TILE_COLORS = ['#540569', '#7c3aed', '#a21caf', '#be123c', '#0f766e', '#b45309', '#2563eb', '#15803d'];

  /* ---------- Runtime state ---------- */

  var S = null;
  var viewKey = '';
  var popover = null; // kept for future inline menus; panels are used instead
  var modalOnClose = null;
  var confirmResolve = null;
  var appInfo = null;

  var historyEntries = [];
  var historyQuery = '';
  var bookmarkQuery = '';
  var vaultEntries = [];
  var vaultQuery = '';
  var vaultError = '';
  var editorEntry = null;
  var shieldData = null;
  var extData = [];
  var clockTimer = null;

  var lastTabsSig = '';
  var lastWallKey = '';
  var dragTabId = 0;
  var uiEventSeen = false;
  var windowFocused = true;

  /* ---------- Tauri bridge ---------- */

  function call(name, args) {
    if (!LIVE) return mockCall(name, args || {});
    return TAURI.core.invoke('poetry', { cmd: name, args: args || {}, token: TOKEN });
  }

  async function act(name, args) {
    try {
      return await call(name, args || {});
    } catch (err) {
      toast(errorText(err), 'error');
      return null;
    }
  }

  async function quiet(name, args) {
    try { return await call(name, args || {}); } catch (err) { return null; }
  }

  function toast(text, kind) {
    if (!text) return;
    var el = document.createElement('div');
    el.className = 'toast' + (kind ? ' ' + kind : '');
    el.innerHTML = '<i></i><span>' + esc(text) + '</span>';
    $('#toasts').appendChild(el);
    setTimeout(function () {
      el.classList.add('leaving');
      setTimeout(function () { el.remove(); }, 240);
    }, 4200);
  }

  function fileSrc(path) {
    if (!path) return '';
    try {
      if (TAURI && TAURI.core && typeof TAURI.core.convertFileSrc === 'function') return TAURI.core.convertFileSrc(path);
      if (TAURI && TAURI.tauri && typeof TAURI.tauri.convertFileSrc === 'function') return TAURI.tauri.convertFileSrc(path);
    } catch (e) {}
    return '';
  }

  /* ---------- State ---------- */

  function activeTab() {
    if (!S || !S.tabs || !S.tabs.length) return null;
    return S.tabs[S.active] || S.tabs[0] || null;
  }

  function activeUrl() {
    var tab = activeTab();
    return tab ? (tab.url || '') : '';
  }

  function syncWindowControls(maximized) {
    var value = !!maximized;
    document.body.classList.toggle('window-maximized', value);
    var button = $('#win-max');
    if (!button) return;
    var label = value ? 'Restore' : 'Maximize';
    button.title = label;
    button.setAttribute('aria-label', label + ' window');
  }

  function applyState(next) {
    if (!next) return;
    var previousPanel = S ? S.panel : null;
    S = next;
    var settings = S.settings || {};
    applySettingsVisuals(settings);
    applyWallpaper(settings.wallpaper || {});
    renderTabs();
    renderToolbar();
    renderBookmarksBar();

    var panel = S.panel || null;
    var tab = activeTab();
    var pageShowing = !panel && !S.newtab && !!(tab && tab.url);
    document.body.classList.toggle('page-mode', LIVE && pageShowing);
    document.body.classList.toggle('mock-page', !LIVE && pageShowing);

    var key = panel ? 'panel:' + panel : (S.newtab ? 'newtab' : (pageShowing ? 'page' : 'blank'));
    if (key !== viewKey) {
      viewKey = key;
      if (document.querySelector('.modal-root.open')) closeModal();
      renderSurface();
    } else if (panel && previousPanel === panel) {
      patchPanel(panel);
    }
    if (S.vault) {
      var dot = $('#vault-dot');
      if (dot) dot.hidden = !(S.vault.unlocked && S.vault.count > 0);
    }
  }

  function applySettingsVisuals(s) {
    var body = document.body;
    var root = document.documentElement;
    body.classList.remove('theme-ink', 'theme-paper', 'theme-contrast');
    body.classList.add('theme-' + (['ink', 'paper', 'contrast'].indexOf(s.theme) >= 0 ? s.theme : 'ink'));
    body.classList.remove('density-compact', 'density-cozy', 'density-roomy');
    body.classList.add('density-' + (['compact', 'cozy', 'roomy'].indexOf(s.density) >= 0 ? s.density : 'cozy'));
    body.classList.remove('tabstyle-soft', 'tabstyle-sharp', 'tabstyle-minimal');
    body.classList.add('tabstyle-' + (['soft', 'sharp', 'minimal'].indexOf(s.tab_style) >= 0 ? s.tab_style : 'soft'));
    body.classList.toggle('no-motion', s.motion === false || s.mode === 'lightweight');
    root.style.setProperty('--font-scale', String(Math.max(0.8, Math.min(1.45, Number(s.font_scale) || 1))));

    var radius = Math.max(0, Math.min(32, Number(s.radius) || 16));
    root.style.setProperty('--radius', radius + 'px');
    root.style.setProperty('--chrome-h', (108 + (s.bookmarks_bar ? 30 : 0)) + 'px');

    var c;
    if (s.combo === 'custom' && s.custom_colors && hexOk(s.custom_colors.primary)) {
      c = {
        c1: s.custom_colors.primary,
        c2: hexOk(s.custom_colors.secondary) ? s.custom_colors.secondary : DEFAULT_COMBO.c2,
        c3: hexOk(s.custom_colors.accent) ? s.custom_colors.accent : DEFAULT_COMBO.c3,
        bg: hexOk(s.custom_colors.background) ? s.custom_colors.background : DEFAULT_COMBO.bg,
        bg2: hexOk(s.custom_colors.background) ? s.custom_colors.background : DEFAULT_COMBO.bg2
      };
    } else {
      c = COMBOS.filter(function (x) { return x.id === s.combo; })[0] || DEFAULT_COMBO;
    }
    root.style.setProperty('--primary', c.c1);
    root.style.setProperty('--secondary', c.c2);
    root.style.setProperty('--accent', c.c3);
    root.style.setProperty('--bg', c.bg);
    root.style.setProperty('--bg-2', c.bg2);
    root.style.setProperty('--tint', c.c1);
    root.style.setProperty('--tint-2', c.c2);
  }

  function applyWallpaper(w) {
    var body = document.body;
    var video = $('#wall-video');
    var image = $('#wall-image');
    var root = document.documentElement;
    var kind = w.kind || 'aurora';
    var key = kind + '|' + (w.path || '');

    if (key !== lastWallKey) {
      lastWallKey = key;
      body.classList.remove('wall-video', 'wall-image', 'wall-grid-mode', 'wall-ink', 'wall-paper', 'wall-none');
      if (video) {
        video.pause();
        video.removeAttribute('src');
        try { video.load(); } catch (e) {}
      }
      if (image) image.removeAttribute('src');

      if (kind === 'video') {
        var src = w.path ? fileSrc(w.path) : 'assets/bloom.mp4';
        if (!src) src = 'assets/bloom.mp4';
        if (src && video) {
          video.src = src;
          video.loop = true;
          video.muted = true;
          video.playsInline = true;
          var play = video.play();
          if (play && play.catch) play.catch(function () {});
        }
        body.classList.add('wall-video');
      } else if (kind === 'image' && w.path && image) {
        image.src = fileSrc(w.path);
        body.classList.add('wall-image');
      } else if (kind === 'grid') {
        body.classList.add('wall-grid-mode');
      } else if (kind === 'paper') {
        body.classList.add('wall-paper');
      } else if (kind === 'none') {
        body.classList.add('wall-none');
      } else if (kind === 'ink') {
        body.classList.add('wall-ink');
      }
    }

    root.style.setProperty('--wall-dim', String(Math.max(0, Math.min(0.9, Number(w.dim == null ? 0.28 : w.dim)))));
    root.style.setProperty('--wall-blur', Math.max(0, Math.min(24, Number(w.blur) || 0)) + 'px');
    updateWallpaperPlayback();
  }

  function updateWallpaperPlayback() {
    var video = $('#wall-video');
    if (!video) return;
    var w = (S && S.settings && S.settings.wallpaper) || {};
    if (w.kind !== 'video') return;
    var lightweight = !!(S && S.settings && S.settings.mode === 'lightweight');
    if (w.paused || lightweight || !windowFocused) {
      video.pause();
      return;
    }
    if (video.src && video.paused) {
      var play = video.play();
      if (play && play.catch) play.catch(function () {});
    }
  }

  /* ---------- Chrome chrome ---------- */

  function renderTabs() {
    var tabs = S.tabs || [];
    var sig = JSON.stringify([S.active, tabs.map(function (t) {
      return [t.id, t.title, t.url, t.loading, t.secure, t.favicon, t.suspended];
    })]);
    if (sig === lastTabsSig) return;
    lastTabsSig = sig;
    var box = $('#tabs');
    box.innerHTML = tabs.map(tabHTML).join('');
    var active = box.querySelector('.tab.active');
    if (active && active.scrollIntoView) {
      try { active.scrollIntoView({ block: 'nearest', inline: 'nearest' }); } catch (e) {}
    }
  }

  function tabHTML(tab) {
    var active = S.tabs[S.active] && S.tabs[S.active].id === tab.id;
    var title = tab.title || (tab.url ? hostOf(tab.url) : 'New tab');
    var favicon;
    if (tab.loading) {
      favicon = '<span class="tab-favicon spinner"></span>';
    } else if (tab.favicon) {
      favicon = '<span class="tab-favicon"><img src="' + esc(tab.favicon) + '" alt="" onerror="this.style.display=\'none\'"></span>';
    } else {
      favicon = '<span class="tab-favicon">' + esc(initials(title)) + '</span>';
    }
    return '<button class="tab' + (active ? ' active' : '') + '" data-tab="' + tab.id + '" role="tab" aria-selected="' + (!!active) + '" title="' + esc(title) + '" draggable="true"' + (tab.suspended ? ' style="opacity:.6"' : '') + '>' +
      favicon +
      '<span class="tab-title">' + esc(title) + '</span>' +
      '<span class="tab-close" data-close-tab="' + tab.id + '" role="button" aria-label="Close tab">' + icon('close') + '</span>' +
      '</button>';
  }

  function renderToolbar() {
    var tab = activeTab();
    var settings = S.settings || {};
    var url = tab ? (tab.url || '') : '';
    var back = $('#back');
    var forward = $('#forward');
    if (back) back.disabled = !(tab && tab.can_back);
    if (forward) forward.disabled = !(tab && tab.can_forward);
    var reload = $('#reload');
    if (reload) reload.classList.toggle('loading', !!(tab && tab.loading));

    var security = $('#security');
    if (security) {
      security.classList.toggle('secure', !!(tab && tab.secure));
      security.title = tab && tab.secure ? 'Secure connection' : 'Not a secure connection';
    }

    var input = $('#url-input');
    if (input && document.activeElement !== input) input.value = (tab && (tab.input || tab.url)) || '';

    var star = $('#bookmark-star');
    if (star) {
      var marked = !!(url && (S.bookmarks || []).some(function (b) { return b.url === url; }));
      star.classList.toggle('active', marked);
      star.disabled = !url;
    }
    var badge = $('#ai-badge');
    if (badge) badge.hidden = !(tab && tab.allow_ai);

    var blocked = S.shield ? (S.shield.site_blocked || 0) : 0;
    $('#shield-count').textContent = fmtNum(blocked);
    var off = !S.shield || !S.shield.enabled || S.shield.allowed;
    $('#shield-button').classList.toggle('off', off);

    var mode = settings.mode || 'normal';
    var modeButton = $('#mode-button');
    if (modeButton) modeButton.dataset.mode = mode;
    $('#mode-label').textContent = cap(mode);
    var progress = $('#progress');
    if (progress) progress.classList.toggle('loading', !!(tab && tab.loading));
  }

  function renderBookmarksBar() {
    var bar = $('#bookmarks-bar');
    var show = !!(S.settings && S.settings.bookmarks_bar);
    bar.hidden = !show;
    if (!show) return;
    var marks = S.bookmarks || [];
    if (!marks.length) {
      bar.innerHTML = '<span class="bookmarks-empty">Bookmark a page with Ctrl+D and it appears here.</span>';
      return;
    }
    bar.innerHTML = marks.slice(0, 40).map(function (b) {
      return '<button class="bookmark-chip" data-nav="' + esc(safeUrl(b.url)) + '" title="' + esc(b.title + ' — ' + b.url) + '">' +
        '<i class="bm-dot"></i><span>' + esc(b.title || hostOf(b.url) || b.url) + '</span></button>';
    }).join('');
  }

  function updateClock() {
    var now = new Date();
    var time = $('[data-time]');
    var date = $('[data-date]');
    if (time) time.textContent = now.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
    if (date) date.textContent = now.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric' });
  }

  function startClock() {
    if (clockTimer) clearInterval(clockTimer);
    clockTimer = setInterval(updateClock, 15000);
    updateClock();
  }

  /* ---------- Surface ---------- */

  function renderSurface() {
    var panel = S.panel || null;
    if (!panel) {
      if (S.newtab) {
        $('#surface').innerHTML = newTabHTML();
      } else if (!LIVE) {
        $('#surface').innerHTML = mockPageHTML();
      } else {
        $('#surface').innerHTML = '';
      }
      $('#surface').scrollTop = 0;
      return;
    }
    $('#surface').scrollTop = 0;
    if (panel === 'settings') return renderSettings();
    if (panel === 'menu') return renderMenu();
    if (panel === 'modes') return renderModes();
    if (panel === 'history') return void renderHistory();
    if (panel === 'bookmarks') return renderBookmarks();
    if (panel === 'shields') return void renderShields();
    if (panel === 'vault') return void renderVault();
    if (panel === 'extensions') return void renderExtensions();
    if (panel === 'about') return void renderAbout();
    return renderSettings();
  }

  function patchPanel(panel) {
    if (panel === 'bookmarks') renderBookmarkRows();
    if (panel === 'menu') {
      var toggle = $('#menu-bar-state');
      if (toggle) toggle.textContent = S.settings && S.settings.bookmarks_bar ? 'Hide bookmarks bar' : 'Show bookmarks bar';
    }
    if (panel === 'shields') {
      var count = $('#shield-session-count');
      if (count && S.shield) count.textContent = fmtNum(S.shield.blocked || 0);
    }
  }

  /* ---------- New tab ---------- */

  function greeting() {
    var h = new Date().getHours();
    if (h < 5) return 'Still awake';
    if (h < 12) return 'Good morning';
    if (h < 18) return 'Good afternoon';
    return 'Good evening';
  }

  function newTabHTML() {
    var s = S.settings || {};
    var nt = s.newtab || {};
    var mode = s.mode || 'normal';
    var quote = QUOTES[new Date().getDate() % QUOTES.length];
    var sites = (S.top_sites && S.top_sites.length ? S.top_sites : DEFAULT_SITES).slice(0, 8);
    var shieldOn = !S.shield || S.shield.enabled;
    var blocked = S.shield ? (S.shield.blocked || 0) : 0;
    var vault = S.vault || { exists: false, unlocked: false, count: 0 };

    var quick = '';
    if (nt.top_sites !== false) {
      quick = '<div class="quick-links">' + sites.map(function (site, index) {
        var host = site.host || hostOf(site.url) || site.title;
        return '<button class="quick-link" data-nav="' + esc(safeUrl(site.url)) + '" title="' + esc(host) + '">' +
          '<span class="quick-tile" style="--tile:' + TILE_COLORS[index % TILE_COLORS.length] + '">' + esc(initials(host)) + '</span>' +
          '<span>' + esc(host) + '</span></button>';
      }).join('') + '</div>';
    }

    var cards = '';
    if (nt.shields !== false) {
      cards += '<button class="nt-card" data-panel="shields">' +
        '<div class="label">' + icon('shield') + ' Shields</div>' +
        '<div class="value">' + fmtNum(blocked) + ' <small>blocked</small></div>' +
        '<div class="sub">' + (shieldOn ? 'EasyList, EasyPrivacy and Poetry Base are guarding this session.' : 'Shields are paused. Turn them back on in one tap.') + '</div>' +
        '</button>';
    }
    cards += '<button class="nt-card" data-panel="vault">' +
      '<div class="label">' + icon('key') + ' Vault</div>' +
      '<div class="value">' + (vault.exists ? (vault.unlocked ? vault.count : 'Sealed') : 'Empty') + '</div>' +
      '<div class="sub">' + (vault.exists ? 'Argon2id + XChaCha20. Stored only on this computer.' : 'Create an encrypted vault for your logins.') + '</div>' +
      '</button>';
    if (nt.modes !== false) {
      cards += '<div class="nt-card modes">' +
        '<div class="label">' + icon('gauge') + ' Performance</div>' +
        '<div class="mode-dots">' + MODES.map(function (m) {
          return '<button class="mode-dot' + (mode === m.id ? ' active' : '') + '" data-mode="' + m.id + '">' + cap(m.id) + '</button>';
        }).join('') + '</div>' +
        '</div>';
    }

    return '<div class="newtab">' +
      '<div class="nt-top">' +
        (nt.clock !== false ? '<div class="clock"><span data-time></span><small data-date></small></div>' : '<span></span>') +
        (nt.greeting !== false ? '<div class="greeting"><strong>' + esc(greeting()) + '</strong>' + esc(new Date().toLocaleDateString(undefined, { weekday: 'long' })) + ' · Poetry is ready</div>' : '<span></span>') +
      '</div>' +
      '<div class="nt-center">' +
        '<span class="eyebrow"><i></i>Brave Search · Shields ' + (shieldOn ? 'up' : 'off') + ' · ' + esc(APP_VERSION) + '</span>' +
        '<h1 class="wordmark">Poet<em>ry</em></h1>' +
        '<p class="tagline">A quiet, violet place to read the internet. Brave Search by default, ads filtered before they land, and a vault for the passwords you keep close.</p>' +
        (nt.search !== false ? '<form class="nt-search" data-act="nt-search"><span class="search-glyph">' + icon('search') + '</span>' +
          '<input name="q" id="nt-input" type="text" placeholder="Search Brave — or type an address" autocomplete="off" spellcheck="false">' +
          '<button class="nt-go" type="submit">Search</button></form>' : '') +
        '<div class="nt-hints"><span>Try</span>' +
          '<button data-nt-hint="+ai ">+ai summaries</button>' +
          '<button data-panel="history">History</button>' +
          '<button data-panel="bookmarks">Bookmarks</button>' +
          '<button data-panel="shields">Shields</button>' +
        '</div>' +
      '</div>' +
      '<div class="nt-lower">' + quick + '<div class="nt-cards">' + cards + '</div></div>' +
      '<div class="nt-footer">' +
        (nt.quote !== false ? '<span class="nt-quote">“' + esc(quote.text) + '” — ' + esc(quote.author) + '</span>' : '<span></span>') +
        '<span class="made"><i></i> Poetry ' + esc(APP_VERSION) + ' · built in Rust</span>' +
      '</div>' +
      '</div>';
  }

  /* ---------- Panel helpers ---------- */

  function panelShell(name, eyebrow, title, sub, actions, body) {
    return '<div class="panel" data-panel-name="' + esc(name) + '">' +
      '<div class="panel-head"><div>' +
        '<span class="eyebrow"><i></i>' + eyebrow + '</span>' +
        '<h1 class="panel-title">' + title + '</h1>' +
        '<p class="panel-sub">' + sub + '</p>' +
      '</div><div class="panel-actions">' + (actions || '') + '</div></div>' +
      body +
      '</div>';
  }

  function rowToggle(key, on, label, hint, dataset) {
    var attr = dataset || 'setting';
    return '<div class="row"><div class="row-copy"><strong>' + esc(label) + '</strong>' +
      (hint ? '<small>' + esc(hint) + '</small>' : '') +
      '</div><div class="row-control"><button class="toggle' + (on ? ' on' : '') + '" data-' + attr + '="' + esc(key) + '" role="switch" aria-checked="' + (!!on) + '" aria-label="' + esc(label) + '"></button></div></div>';
  }

  function slider(key, min, max, step, value, display) {
    var pct = max === min ? 0 : ((Number(value) - min) / (max - min)) * 100;
    return '<div class="slider"><input type="range" min="' + min + '" max="' + max + '" step="' + step + '" value="' + value + '" data-slider="' + key + '" style="--fill:' + Math.max(0, Math.min(100, pct)) + '%"><output>' + esc(display) + '</output></div>';
  }

  function modePreview(id) {
    if (id === 'lightweight') return 'linear-gradient(135deg,#0c0712,#24122e 60%,#5d4268)';
    if (id === 'speed') return 'linear-gradient(135deg,#0c0712,#3a0d4a 48%,#b56bff)';
    return 'linear-gradient(135deg,#0c0712,#2a0d38 60%,#540569)';
  }

  function settingsSection(id, title, note, body) {
    return '<section class="settings-section" id="sec-' + id + '">' +
      '<div class="section-head"><h2 class="section-title">' + esc(title) + '</h2><span class="section-note">' + esc(note) + '</span></div>' + body + '</section>';
  }

  function emptyState(mark, title, text) {
    return '<div class="empty-state"><div class="empty-mark">' + icon(mark) + '</div><strong>' + esc(title) + '</strong><p>' + esc(text) + '</p></div>';
  }

  /* ---------- Settings ---------- */

  function renderSettings() {
    var s = S.settings || {};
    var nt = s.newtab || {};
    var wall = s.wallpaper || {};
    var custom = s.custom_colors || { primary: DEFAULT_COMBO.c1, secondary: DEFAULT_COMBO.c2, accent: DEFAULT_COMBO.c3, background: DEFAULT_COMBO.bg };
    var info = appInfo || {};
    var isCustomEngine = !ENGINES.some(function (e) { return e[0] === s.search_engine; });

    var navItems = [
      ['appearance', 'Appearance', 'palette'],
      ['wallpaper', 'Wallpaper', 'wallpaper'],
      ['newtab', 'New tab', 'sparkle'],
      ['search', 'Search & AI', 'search'],
      ['performance', 'Performance', 'gauge'],
      ['privacy', 'Privacy', 'shield'],
      ['vault', 'Vault', 'key'],
      ['extensions', 'Extensions', 'grid'],
      ['advanced', 'Advanced', 'sliders'],
      ['about', 'About', 'info']
    ];
    var nav = navItems.map(function (item, index) {
      return '<button' + (index === 0 ? ' class="active"' : '') + ' data-scroll="' + item[0] + '">' + icon(item[2]) + esc(item[1]) + '</button>';
    }).join('');

    var themes = [
      ['ink', 'Ink', 'Deep violet glass', ''],
      ['paper', 'Paper', 'Daylight lilac', ' theme-paper-preview'],
      ['contrast', 'Contrast', 'Pure black', ' theme-contrast-preview']
    ];
    var themeCards = themes.map(function (t) {
      return '<button class="choice-card' + t[3] + (s.theme === t[0] ? ' active' : '') + '" data-theme="' + t[0] + '">' +
        '<div class="choice-preview"></div><strong>' + esc(t[1]) + '</strong><small>' + esc(t[2]) + '</small></button>';
    }).join('');

    var comboCards = COMBOS.map(function (c) {
      var swatch = 'linear-gradient(120deg,' + c.c1 + ',' + c.c2 + ' 55%,' + c.c3 + ')';
      return '<button class="combo' + (s.combo === c.id ? ' active' : '') + '" data-combo="' + c.id + '" title="' + esc(c.name + ' — ' + c.c1.toUpperCase()) + '">' +
        '<span class="combo-swatch" style="--swatch:' + swatch + '"></span>' +
        '<span class="combo-name">' + esc(c.name) + '</span>' +
        '<span class="combo-hex">' + esc(c.c1.toUpperCase()) + '</span></button>';
    }).join('');

    var colorFields = [
      ['primary', 'Primary', custom.primary],
      ['secondary', 'Secondary', custom.secondary],
      ['accent', 'Accent', custom.accent],
      ['background', 'Canvas', custom.background]
    ].map(function (f) {
      var value = hexOk(f[2]) ? f[2] : DEFAULT_COMBO.c1;
      return '<label class="color-field"><input type="color" data-color="' + f[0] + '" value="' + esc(value) + '"><span>' + esc(value.toUpperCase()) + '</span></label>';
    }).join('');

    var appearance = settingsSection('appearance', 'Appearance', 'theme · colour · type',
      '<div class="card card-pad">' +
        '<div class="row" style="border:0;min-height:0;padding-top:0"><div class="row-copy"><strong>Theme</strong><small>Ink is the deep violet default. Paper is daylight. Contrast is pure black.</small></div></div>' +
        '<div class="theme-grid">' + themeCards + '</div>' +
      '</div>' +
      '<div class="card card-pad" style="margin-top:10px">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Colour combination</strong><small>48 palettes — every one built around #540569, the violet Poetry is named after.</small></div>' +
        '<span class="site-pill">#540569</span></div>' +
        '<div class="combo-grid">' + comboCards + '</div>' +
      '</div>' +
      '<div class="card card-pad" style="margin-top:10px">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Custom colours</strong><small>Pick four colours; Poetry derives the glows, borders and glass from them.</small></div>' +
        '<button class="btn btn-sm" data-act="apply-custom">Apply custom</button></div>' +
        '<div class="custom-colors">' + colorFields + '</div>' +
      '</div>' +
      '<div class="card card-pad" style="margin-top:10px">' +
        '<div class="row"><div class="row-copy"><strong>Density</strong><small>How much air the interface keeps around controls.</small></div>' +
          '<select class="control-select" data-select="density">' +
            ['compact', 'cozy', 'roomy'].map(function (d) { return '<option value="' + d + '"' + (s.density === d ? ' selected' : '') + '>' + cap(d) + '</option>'; }).join('') +
          '</select></div>' +
        '<div class="row"><div class="row-copy"><strong>Corner radius</strong><small>From sharp editorial edges to soft glass.</small></div>' + slider('radius', 0, 32, 1, s.radius || 0, Math.round(s.radius || 0) + 'px') + '</div>' +
        '<div class="row"><div class="row-copy"><strong>Base text size</strong><small>Scales the chrome; pages keep their own type.</small></div>' + slider('font_scale', 0.8, 1.45, 0.05, s.font_scale || 1, Math.round((s.font_scale || 1) * 100) + '%') + '</div>' +
        '<div class="row"><div class="row-copy"><strong>Tab shape</strong><small>Soft glass, sharp editorial, or a minimal underline.</small></div>' +
          '<select class="control-select" data-select="tab_style">' +
            ['soft', 'sharp', 'minimal'].map(function (t) { return '<option value="' + t + '"' + (s.tab_style === t ? ' selected' : '') + '>' + cap(t) + '</option>'; }).join('') +
          '</select></div>' +
        rowToggle('bookmarks_bar', !!s.bookmarks_bar, 'Bookmarks bar', 'A quiet strip of saved pages under the address bar. Ctrl+Shift+B.', 'setting') +
        rowToggle('motion', s.motion !== false, 'Interface motion', 'Drift, rise and shimmer animations. Off respects a calmer machine.', 'setting') +
      '</div>');

    var wallChoices = [
      ['aurora', 'Aurora'],
      ['ink', 'Ink'],
      ['grid', 'Grid'],
      ['paper', 'Paper'],
      ['video', 'Bloom (video)']
    ].map(function (w) {
      return '<button class="wall-choice' + (wall.kind === w[0] ? ' active' : '') + '" data-wall="' + w[0] + '">' +
        '<span class="wp ' + w[0] + '"></span><span>' + esc(w[1]) + '</span></button>';
    }).join('');

    var wallpaper = settingsSection('wallpaper', 'Wallpaper', 'aurora · video · your file',
      '<div class="card card-pad">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Backdrop</strong><small>Video walls are muted, looped and pause when Poetry is not in front.</small></div>' +
        '<div class="row-control"><button class="btn btn-sm" data-act="choose-wallpaper">' + icon('folder') + ' Choose file</button>' +
        '<button class="btn btn-sm" data-act="wall-clear">Reset</button></div></div>' +
        '<div class="wallpaper-grid">' + wallChoices + '</div>' +
        '<div class="wall-settings">' +
          '<div class="wall-setting"><span>Dim</span>' + slider('wall_dim', 0, 0.8, 0.02, wall.dim == null ? 0.28 : wall.dim, Math.round((wall.dim == null ? 0.28 : wall.dim) * 100) + '%') + '</div>' +
          '<div class="wall-setting"><span>Blur</span>' + slider('wall_blur', 0, 24, 1, wall.blur || 0, Math.round(wall.blur || 0) + 'px') + '</div>' +
        '</div>' +
        '<div class="row" style="margin-top:4px"><div class="row-copy"><strong>Your file</strong><small>' + (wall.path ? esc(basename(wall.path)) : 'No image or video chosen yet.') + '</small></div>' +
          (wall.kind === 'video' ? '<div class="row-control"><span class="section-note">Pause</span><button class="toggle' + (wall.paused ? ' on' : '') + '" data-wall-pause="1" role="switch" aria-checked="' + (!!wall.paused) + '" aria-label="Pause video wallpaper"></button></div>' : '') + '</div>' +
      '</div>');

    var newtab = settingsSection('newtab', 'New tab', 'what greets you',
      '<div class="card card-pad">' +
        rowToggle('clock', nt.clock !== false, 'Clock', 'The time, set in the editorial serif.', 'nt') +
        rowToggle('greeting', nt.greeting !== false, 'Greeting', 'A small line that knows the hour.', 'nt') +
        rowToggle('search', nt.search !== false, 'Search field', 'Brave Search, right on the new tab.', 'nt') +
        rowToggle('top_sites', nt.top_sites !== false, 'Quick links', 'Your most-visited sites, quietly ranked.', 'nt') +
        rowToggle('modes', nt.modes !== false, 'Performance modes', 'The three-mode switch on the new tab.', 'nt') +
        rowToggle('shields', nt.shields !== false, 'Shields card', 'A live count of what was blocked today.', 'nt') +
        rowToggle('quote', nt.quote !== false, 'Poetry line', 'A line of verse at the foot of the page.', 'nt') +
      '</div>');

    var search = settingsSection('search', 'Search & AI', 'brave by default',
      '<div class="card card-pad">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Search engine</strong><small>Brave Search is the default. Pick another or paste a custom URL with %s.</small></div>' +
          '<select class="control-select" data-select="engine">' +
            ENGINES.map(function (e) { return '<option value="' + esc(e[0]) + '"' + (s.search_engine === e[0] ? ' selected' : '') + '>' + esc(e[1]) + '</option>'; }).join('') +
            '<option value="custom"' + (isCustomEngine ? ' selected' : '') + '>Custom…</option>' +
          '</select></div>' +
        '<div class="row"><div class="row-copy"><strong>Search URL</strong><small>%s is replaced with the query. The query is form-encoded.</small></div></div>' +
        '<div class="rule-box" style="margin-top:0"><input class="field" id="search-template" value="' + esc(s.search_engine || '') + '" spellcheck="false" aria-label="Search URL"><button class="btn" data-act="save-search">Save</button></div>' +
        '<div style="height:12px"></div>' +
        rowToggle('brave_ai_hidden', s.brave_ai_hidden !== false, 'Hide Brave AI summaries', 'Poetry hides the AI answer box by default. Type +ai in any search to reveal it for that query.', 'setting') +
        '<p class="form-note">The +ai token is stripped from the query before it is sent. Poetry sets a local marker so the page bridge can reveal the summary box only when you asked for it.</p>' +
      '</div>');

    var modeCards = MODES.map(function (m) {
      return '<button class="choice-card' + (s.mode === m.id ? ' active' : '') + '" data-mode="' + m.id + '">' +
        '<div class="choice-preview" style="background:' + modePreview(m.id) + '"></div>' +
        '<strong>' + esc(m.name) + '</strong><small>' + esc(m.desc.split('.')[0]) + '.</small></button>';
    }).join('');

    var performance = settingsSection('performance', 'Performance', 'three speeds',
      '<div class="card card-pad">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Mode</strong><small>Switch any time. Background tabs are suspended in Lightweight, kept hot in Speed.</small></div>' +
        '<span class="site-pill">' + icon('gauge') + ' ' + esc(cap(s.mode || 'normal')) + '</span></div>' +
        '<div class="theme-grid">' + modeCards + '</div>' +
        '<p class="form-note">' + esc((MODES.filter(function (m) { return m.id === (s.mode || 'normal'); })[0] || MODES[1]).desc) + '</p>' +
      '</div>');

    var privacy = settingsSection('privacy', 'Privacy', 'local by default',
      '<div class="card card-pad">' +
        rowToggle('shields_enabled', s.shields_enabled !== false, 'Poetry Shields', 'EasyList, EasyPrivacy and Poetry Base, filtered locally before a request leaves the app.', 'setting') +
        rowToggle('proxy_enabled', s.proxy_enabled !== false, 'Local filtering proxy', 'Routes page traffic through 127.0.0.1 so HTTPS hosts can be checked too. Restart Poetry after changing this.', 'setting') +
        '<div class="row"><div class="row-copy"><strong>Element picker</strong><small>Click anything on a page and Poetry writes a cosmetic rule for it.</small></div>' +
        '<div class="row-control"><button class="btn btn-sm" data-act="shield-pick">' + icon('wand') + ' Pick element</button></div></div>' +
        '<div class="row"><div class="row-copy"><strong>Browsing history</strong><small>' + fmtNum(S.history_count || 0) + ' entries stored on this computer. Never synced.</small></div>' +
        '<div class="row-control"><button class="btn btn-sm" data-panel="history">Open history</button><button class="btn btn-sm danger" data-act="history-clear">Clear</button></div></div>' +
        '<div class="row"><div class="row-copy"><strong>Filter lists</strong><small>Three lists are bundled. Import more from the Shields panel.</small></div>' +
        '<div class="row-control"><button class="btn btn-sm" data-panel="shields">Open Shields</button></div></div>' +
      '</div>');

    var vault = settingsSection('vault', 'Vault', 'encrypted locally',
      '<div class="card card-pad">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Poetry Vault</strong><small>' +
          (S.vault && S.vault.exists ? (S.vault.unlocked ? 'Unlocked · ' + S.vault.count + ' saved logins' : 'Sealed · ' + (S.vault.count || 0) + ' saved logins') : 'Not created yet') +
        '</small></div><div class="row-control"><button class="btn btn-sm primary" data-panel="vault">Open vault</button></div></div>' +
        '<div class="row"><div class="row-copy"><strong>Auto-lock</strong><small>The vault seals itself after this much inactivity.</small></div>' +
          '<select class="control-select" data-select="autolock">' +
            [1, 5, 15, 30, 60, 120].map(function (m) { return '<option value="' + m + '"' + (Number(s.autolock_minutes) === m ? ' selected' : '') + '>' + m + ' min</option>'; }).join('') +
          '</select></div>' +
        '<div class="row"><div class="row-copy"><strong>Encrypted backup</strong><small>Exports the same sealed file. Keep it somewhere you trust.</small></div>' +
        '<div class="row-control"><button class="btn btn-sm" data-act="vault-export">Export</button></div></div>' +
        '<p class="form-note">Argon2id derives the key; XChaCha20-Poly1305 seals it. The master password never leaves this process.</p>' +
      '</div>');

    var extensions = settingsSection('extensions', 'Extensions', 'poetry manifest v1',
      '<div class="card card-pad">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Local extensions</strong><small>' + fmtNum((S.extensions || []).length) + ' installed. Poetry reads a small manifest, content scripts and a toolbar panel — not Chrome APIs.</small></div>' +
        '<div class="row-control"><button class="btn btn-sm" data-panel="extensions">Manage</button><button class="btn btn-sm" data-act="extensions-install">Install folder</button></div></div>' +
        '<p class="form-note">Bundled: Poetry Clean (cosmetic tidy-up) and Focus (quiet reading). Extensions run locally and can add shields rules.</p>' +
      '</div>');

    var infoRows = [
      ['Version', info.version || APP_VERSION],
      ['Profile', info.profile || (S.profile || '')],
      ['Page bridge', info.bridge ? '127.0.0.1:' + info.bridge : 'not running'],
      ['Shield proxy', info.proxy ? '127.0.0.1:' + info.proxy : 'direct'],
      ['Engines', LIVE ? 'WebView2 (Windows) / WebKitGTK (Linux)' : 'browser preview'],
      ['Filter lists', String(info.filters == null ? ((S.shield && S.shield.lists) || []).length : info.filters)],
      ['Extensions', String(info.extensions == null ? (S.extensions || []).length : info.extensions)]
    ].map(function (r) {
      return '<div class="row"><div class="row-copy"><strong>' + esc(r[0]) + '</strong><small class="mono" style="word-break:break-all">' + esc(r[1]) + '</small></div></div>';
    }).join('');

    var advanced = settingsSection('advanced', 'Advanced', 'for the curious',
      '<div class="card card-pad">' + infoRows +
        '<div class="row"><div class="row-copy"><strong>Profile folder</strong><small>Settings, history, bookmarks, filters, extensions and the vault.</small></div>' +
        '<div class="row-control"><button class="btn btn-sm" data-act="open-profile">' + icon('folder') + ' Open</button></div></div>' +
      '</div>' +
      '<div class="card card-pad" style="margin-top:10px">' +
        '<div class="row" style="padding-top:0"><div class="row-copy"><strong>Custom page CSS</strong><small>Injected into every page after load. Up to 60,000 characters.</small></div>' +
        '<button class="btn btn-sm" data-act="save-custom-css">Save CSS</button></div>' +
        '<textarea class="field" id="custom-css" rows="6" spellcheck="false" placeholder="/* e.g. article img { filter: grayscale(1) } */">' + esc(s.custom_css || '') + '</textarea>' +
      '</div>' +
      '<div class="card card-pad" style="margin-top:10px">' +
        '<div class="row" style="border:0"><div class="row-copy"><strong>Reset every setting</strong><small>Theme, colour, search, modes and byte-size limits. History, bookmarks and the vault stay.</small></div>' +
        '<div class="row-control"><button class="btn danger" data-act="settings-reset">Reset</button></div></div>' +
      '</div>');

    var shortcuts = [
      ['New tab', 'Ctrl T'], ['Close tab', 'Ctrl W'], ['Address bar', 'Ctrl L'],
      ['Bookmark', 'Ctrl D'], ['History', 'Ctrl H'], ['Bookmarks', 'Ctrl Shift O'],
      ['Settings', 'Ctrl ,'], ['Bookmarks bar', 'Ctrl Shift B'], ['Reload', 'Ctrl R / F5'],
      ['Back / forward', 'Alt ← / →'], ['Tabs', 'Ctrl 1–9'], ['Zoom', 'Ctrl + / − / 0']
    ].map(function (r) {
      return '<div class="row"><div class="row-copy"><strong>' + esc(r[0]) + '</strong></div><div class="row-control"><kbd class="kbd">' + esc(r[1]) + '</kbd></div></div>';
    }).join('');

    var about = settingsSection('about', 'About', 'poetry 0.1 beta',
      '<div class="card card-pad">' +
        '<h3 style="margin:0;font:400 30px/1.1 var(--display);letter-spacing:-.03em">Poet<em style="color:var(--accent);font-style:normal">ry</em></h3>' +
        '<p class="form-note" style="font-size:11px;margin-top:8px">A browser shell written in Rust. WebView2 renders pages on Windows; WebKitGTK does it on Linux. Shields use Brave\'s open-source adblock engine with EasyList and EasyPrivacy. The vault is Argon2id + XChaCha20-Poly1305.</p>' +
        '<div class="rule-box" style="margin-top:12px"><button class="btn btn-sm" data-panel="about">Open the about page</button></div>' +
      '</div>' +
      '<div class="card card-pad" style="margin-top:10px"><div class="section-head"><h3 class="section-title" style="font-size:16px">Keyboard</h3><span class="section-note">on the chrome</span></div>' + shortcuts + '</div>');

    var body = '<div class="settings-layout"><nav class="settings-nav" aria-label="Settings sections">' + nav + '</nav>' +
      '<div class="settings-body">' + appearance + wallpaper + newtab + search + performance + privacy + vault + extensions + advanced + about + '</div></div>';

    $('#surface').innerHTML = panelShell('settings', 'Preferences', 'Make Poetry <em>yours</em>',
      'Colour, light and motion — tuned to the way you read. Every choice is stored locally.',
      '<button class="btn" data-act="settings-reset">Reset all</button><button class="btn primary" data-act="close-panel">Done</button>',
      body);
  }

  /* ---------- Menu ---------- */

  function commandCard(iconName, title, sub, attrs) {
    return '<button class="command-card" ' + attrs + '><span class="cmd-icon">' + icon(iconName) + '</span>' +
      '<span class="cmd-copy"><strong>' + esc(title) + '</strong><small>' + esc(sub) + '</small></span></button>';
  }

  function renderMenu() {
    var s = S.settings || {};
    var body =
      '<div class="section-head"><h2 class="section-title">Go</h2><span class="section-note">tabs · places</span></div>' +
      '<div class="command-grid">' +
        commandCard('plus', 'New tab', 'Ctrl T — a fresh new tab page', 'data-act="new-tab"') +
        commandCard('history', 'History', fmtNum(S.history_count || 0) + ' pages, stored only here', 'data-panel="history"') +
        commandCard('bookmark', 'Bookmarks', fmtNum((S.bookmarks || []).length) + ' saved pages', 'data-panel="bookmarks"') +
        commandCard('grid', 'Extensions', fmtNum((S.extensions || []).length) + ' local plugins', 'data-panel="extensions"') +
      '</div>' +
      '<div class="section-head" style="margin-top:26px"><h2 class="section-title">Poetry</h2><span class="section-note">tools</span></div>' +
      '<div class="command-grid">' +
        commandCard('shield', 'Shields', (S.shield && S.shield.enabled ? fmtNum(S.shield.blocked || 0) + ' blocked this session' : 'Paused') + ' · filter lists and rules', 'data-panel="shields"') +
        commandCard('key', 'Vault', (S.vault && S.vault.exists ? (S.vault.unlocked ? 'Unlocked' : 'Sealed') + ' · ' + (S.vault.count || 0) + ' logins' : 'Not created yet'), 'data-panel="vault"') +
        commandCard('sliders', 'Settings', 'Appearance, wallpaper, search and modes', 'data-panel="settings"') +
        commandCard('info', 'About Poetry', 'Version ' + APP_VERSION + ' · credits and shortcuts', 'data-panel="about"') +
      '</div>' +
      '<div class="section-head" style="margin-top:26px"><h2 class="section-title">This window</h2><span class="section-note">session</span></div>' +
      '<div class="card card-pad">' +
        '<button class="menu-item" data-act="toggle-bookmarks"><span id="menu-bar-state">' + (s.bookmarks_bar ? 'Hide bookmarks bar' : 'Show bookmarks bar') + '</span><kbd>Ctrl Shift B</kbd></button>' +
        '<div class="menu-sep"></div>' +
        '<button class="menu-item" data-act="zoom-in">' + icon('plus') + ' Zoom in <kbd>Ctrl +</kbd></button>' +
        '<button class="menu-item" data-act="zoom-out">' + icon('minus') + ' Zoom out <kbd>Ctrl −</kbd></button>' +
        '<button class="menu-item" data-act="zoom-reset">' + icon('reset') + ' Actual size <kbd>Ctrl 0</kbd></button>' +
        '<div class="menu-sep"></div>' +
        '<button class="menu-item" data-act="quit">' + icon('close') + ' Quit Poetry</button>' +
      '</div>' +
      '<p class="form-note" style="margin-top:18px">Poetry keeps one session per profile. Tabs reopen exactly where you left them.</p>';

    $('#surface').innerHTML = panelShell('menu', 'Menu', 'Everything, <em>one tap away</em>',
      'A calm command sheet instead of a crowded menu bar. Escape closes it.',
      '<button class="btn primary" data-act="close-panel">Back</button>', body);
  }

  /* ---------- Modes ---------- */

  function renderModes() {
    var s = S.settings || {};
    var cards = MODES.map(function (m) {
      return '<button class="choice-card' + (s.mode === m.id ? ' active' : '') + '" data-mode="' + m.id + '" style="min-height:128px">' +
        '<div class="choice-preview" style="background:' + modePreview(m.id) + '"></div>' +
        '<strong style="font-size:13px">' + esc(m.name) + '</strong><small style="font-size:10px;line-height:1.5">' + esc(m.desc) + '</small></button>';
    }).join('');
    var activeMode = MODES.filter(function (m) { return m.id === (s.mode || 'normal'); })[0] || MODES[1];
    $('#surface').innerHTML = panelShell('modes', 'Performance', 'Choose your <em>pace</em>',
      'The same browser at three temperaments. You can switch at any time — tabs keep their place.',
      '<button class="btn primary" data-act="close-panel">Done</button>',
      '<div class="card card-pad"><div class="section-head" style="margin-bottom:6px"><h2 class="section-title" style="font-size:18px">Current: ' + esc(activeMode.name) + '</h2><span class="section-note">' + (LIVE ? 'window: ' + Math.round((S.window && S.window.w) || 0) + ' × ' + Math.round((S.window && S.window.h) || 0) : 'preview') + '</span></div>' +
      '<div class="theme-grid" style="margin-top:12px">' + cards + '</div>' +
      '<p class="form-note" style="margin-top:14px">Lightweight closes page webviews for background tabs and suspends them until you return. Speed keeps every page warm. Normal sleeps nothing but stays tidy.</p></div>');
  }

  /* ---------- History ---------- */

  async function renderHistory() {
    var data = await quiet('history_list', { query: '', limit: 500 });
    if (!S || S.panel !== 'history') return;
    historyEntries = (data && data.entries) || [];
    var actions = '<button class="btn danger" data-act="history-clear">Clear all</button><button class="btn" data-act="close-panel">Back to page</button>';
    var body = '<div class="card"><div class="card-pad" style="padding-bottom:8px"><div class="list-toolbar"><input class="field" data-search="history" placeholder="Search history" value="' + esc(historyQuery) + '" spellcheck="false"><span class="section-note" id="history-count">' + fmtNum(historyEntries.length) + ' entries</span></div></div>' +
      '<div class="history-list" id="history-rows">' + historyRowsHTML() + '</div></div>';
    $('#surface').innerHTML = panelShell('history', 'Journey', 'Your <em>history</em>',
      'Every visit stays on this machine. Search it, reopen it, or forget a page entirely.', actions, body);
  }

  function historyRowsHTML() {
    var query = historyQuery.trim().toLowerCase();
    var rows = historyEntries.filter(function (e) {
      return !query || (e.title || '').toLowerCase().indexOf(query) >= 0 || (e.url || '').toLowerCase().indexOf(query) >= 0;
    });
    if (!rows.length) return emptyState('history', query ? 'Nothing matches' : 'No history yet', query ? 'Try a shorter word, or a domain like github.' : 'Pages you visit will appear here, newest first, only on this computer.');
    var out = '';
    var label = '';
    rows.forEach(function (e) {
      var day = dayLabel(e.time);
      if (day !== label) {
        label = day;
        out += '<div class="section-note" style="padding:12px 10px 4px;letter-spacing:.08em;text-transform:uppercase">' + esc(day) + '</div>';
      }
      out += '<div class="list-item"><span class="site-tile">' + esc(initials(e.title || hostOf(e.url))) + '</span>' +
        '<button class="list-copy" data-nav="' + esc(safeUrl(e.url)) + '"><strong>' + esc(e.title || hostOf(e.url)) + '</strong><small>' + esc(e.url) + '</small></button>' +
        '<span class="list-meta">' + esc(formatTime(e.time)) + '</span>' +
        '<div class="list-actions"><button class="icon-btn-sm" data-history-remove="' + esc(e.url) + '" title="Remove from history" aria-label="Remove">' + icon('trash') + '</button></div></div>';
    });
    return out;
  }

  function updateHistoryRows() {
    var rows = $('#history-rows');
    if (rows) rows.innerHTML = historyRowsHTML();
    var count = $('#history-count');
    if (count) count.textContent = fmtNum(historyEntries.length) + ' entries';
  }

  /* ---------- Bookmarks ---------- */

  function renderBookmarks() {
    var actions = '<button class="btn" data-act="toggle-bookmarks">' + (S.settings && S.settings.bookmarks_bar ? 'Hide bar' : 'Show bar') + '</button>' +
      '<button class="btn primary" data-act="bookmark-current">Bookmark this page</button><button class="btn" data-act="close-panel">Back to page</button>';
    var body = '<div class="card"><div class="card-pad" style="padding-bottom:8px"><div class="list-toolbar"><input class="field" data-search="bookmarks" placeholder="Search bookmarks" value="' + esc(bookmarkQuery) + '" spellcheck="false"><span class="section-note" id="bookmark-count">' + fmtNum((S.bookmarks || []).length) + ' saved</span></div></div>' +
      '<div class="bookmark-list" id="bookmark-rows">' + bookmarkRowsHTML() + '</div></div>';
    $('#surface').innerHTML = panelShell('bookmarks', 'Library', 'Saved <em>pages</em>',
      'A shelf for the pages you want to find again. The bar can live under the address bar.',
      actions, body);
  }

  function bookmarkRowsHTML() {
    var marks = S.bookmarks || [];
    var query = bookmarkQuery.trim().toLowerCase();
    var rows = marks.filter(function (b) {
      return !query || (b.title || '').toLowerCase().indexOf(query) >= 0 || (b.url || '').toLowerCase().indexOf(query) >= 0;
    });
    if (!rows.length) return emptyState('bookmark', query ? 'Nothing matches' : 'No bookmarks yet', query ? 'Try another word.' : 'Press Ctrl+D on a page, or use the star in the address bar.');
    return rows.map(function (b) {
      return '<div class="list-item"><span class="site-tile">' + esc(initials(b.title || hostOf(b.url))) + '</span>' +
        '<button class="list-copy" data-nav="' + esc(safeUrl(b.url)) + '"><strong>' + esc(b.title || hostOf(b.url)) + '</strong><small>' + esc(b.url) + '</small></button>' +
        '<span class="list-meta">' + esc(timeAgo(b.added)) + '</span>' +
        '<div class="list-actions"><button class="icon-btn-sm" data-bookmark-remove="' + esc(b.url) + '" title="Remove bookmark" aria-label="Remove bookmark">' + icon('trash') + '</button></div></div>';
    }).join('');
  }

  function renderBookmarkRows() {
    var rows = $('#bookmark-rows');
    if (rows) rows.innerHTML = bookmarkRowsHTML();
    var count = $('#bookmark-count');
    if (count) count.textContent = fmtNum((S.bookmarks || []).length) + ' saved';
  }

  /* ---------- Shields ---------- */

  async function renderShields() {
    shieldData = await quiet('shields_stats');
    if (!S || S.panel !== 'shields') return;
    $('#surface').innerHTML = shieldsHTML();
  }

  async function refreshShields() {
    shieldData = await quiet('shields_stats');
    if (!S || S.panel !== 'shields') return;
    $('#surface').innerHTML = shieldsHTML();
  }

  function shieldsHTML() {
    var data = shieldData || {};
    var stats = data.stats || {};
    var siteBlocked = data.site_blocked || 0;
    var requests = stats.requests || 0;
    var blocked = stats.blocked || 0;
    var pct = requests ? Math.min(100, Math.round((blocked / requests) * 100)) : 0;
    var site = data.site || '';
    var enabled = data.enabled !== false;
    var allowed = !!data.allowed;
    var lists = data.lists || [];
    var allowlist = data.allowlist || [];
    var proxy = data.proxy || (S.shield && S.shield.proxy);

    var stateTitle = enabled ? (allowed ? 'Paused here' : 'Shields are up') : 'Shields are down';
    var stateCopy = !enabled
      ? 'Turn them back on to filter ads and trackers on every site. Nothing else changes.'
      : allowed
        ? 'Filtering is off for this site only. Everything else is still guarded.'
        : 'Ads and trackers are filtered before they load. The lists and your rules never leave this computer.';

    var listRows = lists.map(function (list) {
      return '<div class="list-toggle"><div><strong>' + esc(list.name) + (list.builtin ? ' <span class="section-note">bundled</span>' : '') + '</strong><small>' + esc(list.description) + '</small></div>' +
        '<button class="toggle' + (list.enabled ? ' on' : '') + '" data-list="' + esc(list.id) + '" role="switch" aria-checked="' + (!!list.enabled) + '" aria-label="' + esc(list.name) + '"></button></div>';
    }).join('');

    var chips = allowlist.length
      ? '<div class="allow-chips">' + allowlist.map(function (host) {
        return '<span class="allow-chip">' + esc(host) + '<button data-allow-remove="' + esc(host) + '" title="Remove from allowlist" aria-label="Remove ' + esc(host) + '">' + icon('close') + '</button></span>';
      }).join('') + '</div>'
      : '<p class="form-note">No allowlisted sites. Pause Shields on a site and it will appear here.</p>';

    var hero =
      '<div class="shield-hero">' +
        '<div class="card shield-stat-card">' +
          '<div class="ring" style="--pct:' + pct + '"><div class="ring-inner"><strong>' + fmtNum(blocked) + '</strong><span>blocked</span></div></div>' +
          '<div class="shield-copy"><h3>' + esc(stateTitle) + '</h3><p>' + esc(stateCopy) + '</p>' +
            '<div class="shield-site"><span class="site-pill"><i></i>' + esc(site || 'No site open') + '</span>' +
              '<button class="btn btn-sm" data-act="shield-global">' + (enabled ? 'Turn off' : 'Turn on') + '</button>' +
              (site ? '<button class="btn btn-sm" data-act="shield-site">' + (allowed ? 'Resume on this site' : 'Pause on this site') + '</button>' : '') +
              '<button class="btn btn-sm ghost" data-act="shield-pick">' + icon('wand') + ' Pick an element</button>' +
            '</div>' +
          '</div>' +
        '</div>' +
        '<div class="card card-pad">' +
          '<div class="row" style="padding-top:0"><div class="row-copy"><strong>This session</strong><small>All tabs since Poetry started</small></div><span class="site-pill" id="shield-session-count">' + fmtNum(blocked) + '</span></div>' +
          '<div class="row"><div class="row-copy"><strong>Requests seen</strong><small>Every request the proxy or engine inspected</small></div><span class="mono tiny">' + fmtNum(requests) + '</span></div>' +
          '<div class="row"><div class="row-copy"><strong>Block rate</strong><small>Share of checked requests that were stopped</small></div><span class="mono tiny">' + pct + '%</span></div>' +
          '<div class="row"><div class="row-copy"><strong>Filter proxy</strong><small>HTTPS is filtered at the host level — Poetry never decrypts TLS.</small></div><span class="mono tiny">' + (proxy ? '127.0.0.1:' + proxy : 'direct') + '</span></div>' +
          '<div class="row"><div class="row-copy"><strong>On this site</strong><small>Blocked requests for the active host</small></div><span class="mono tiny">' + fmtNum(siteBlocked) + '</span></div>' +
        '</div>' +
      '</div>';

    var listsCard = '<div class="card card-pad" style="margin-top:12px">' +
      '<div class="section-head"><h2 class="section-title" style="font-size:18px">Filter lists</h2><span class="section-note">' + lists.length + ' installed</span></div>' +
      listRows +
      '<div class="pill-row" style="margin-top:12px"><button class="btn btn-sm" data-act="shields-rebuild">' + icon('reset') + ' Rebuild engine</button>' +
      '<button class="btn btn-sm" data-act="shields-import">' + icon('download') + ' Import list</button></div>' +
      '</div>';

    var rulesCard = '<div class="card card-pad" style="margin-top:12px">' +
      '<div class="section-head"><h2 class="section-title" style="font-size:18px">Your rules</h2><span class="section-note">easylist syntax</span></div>' +
      '<p class="form-note" style="margin-top:0">Add a network rule like <span class="mono">||ads.example^</span> or a cosmetic rule like <span class="mono">example.com##.promo</span>.</p>' +
      '<form class="rule-box" data-act="shield-add-rule"><input class="field" name="rule" placeholder="||ads.example^" spellcheck="false" aria-label="Custom filter rule"><button class="btn primary" type="submit">Add rule</button></form>' +
      '<div class="section-head" style="margin-top:20px"><h2 class="section-title" style="font-size:18px">Allowlist</h2><span class="section-note">shields paused</span></div>' +
      chips +
      '</div>';

    return panelShell('shields', 'Protection', 'Poetry <em>Shields</em>',
      'Brave\'s adblock engine, bundled lists, and rules you own — all evaluated locally.',
      '<button class="btn" data-act="shields-rebuild">Rebuild</button><button class="btn primary" data-act="close-panel">Back to page</button>',
      hero + listsCard + rulesCard);
  }

  /* ---------- Vault ---------- */

  async function renderVault() {
    var status = await quiet('vault_status');
    if (!S || S.panel !== 'vault') return;
    if (status && status.vault) S.vault = status.vault;
    var v = S.vault || { exists: false, unlocked: false, count: 0, autolock_minutes: 5 };
    if (v.unlocked) {
      var listed = await quiet('vault_list');
      if (!S || S.panel !== 'vault') return;
      if (!listed) {
        var again = await quiet('vault_status');
        if (again && again.vault) S.vault = again.vault;
        if (S.vault && !S.vault.unlocked) return renderVault();
      }
      vaultEntries = (listed && listed.entries) || [];
    } else {
      vaultEntries = [];
    }
    $('#surface').innerHTML = vaultHTML(v);
  }

  function vaultHTML(v) {
    if (!v.exists) {
      return panelShell('vault', 'Vault', 'Create your <em>vault</em>',
        'One master password, sealed with Argon2id and XChaCha20-Poly1305. It never leaves this computer.',
        '<button class="btn" data-act="close-panel">Back</button>',
        '<div class="card vault-lock">' +
          '<div class="vault-emblem">' + icon('lock') + '</div>' +
          '<h3>Set a master password</h3>' +
          '<p>Use a long phrase you will remember. There is no recovery — the file is encrypted, not escrowed.</p>' +
          (vaultError ? '<p class="extension-error" style="margin:0 0 10px">' + esc(vaultError) + '</p>' : '') +
          '<form class="vault-form" data-act="vault-create">' +
            '<input class="field" type="password" name="password" placeholder="Master password" autocomplete="new-password" required minlength="8">' +
            '<input class="field" type="password" name="confirm" placeholder="Repeat it" autocomplete="new-password" required minlength="8">' +
            '<button class="btn primary" type="submit">Create vault</button>' +
          '</form>' +
          '<div class="vault-note">' + icon('shield') + ' Encrypted on this machine · no sync</div>' +
        '</div>');
    }

    if (!v.unlocked) {
      return panelShell('vault', 'Vault', 'Your vault is <em>sealed</em>',
        'Unlock it to copy a password when you need it. Poetry locks it again after ' + (v.autolock_minutes || 5) + ' minutes.',
        '<button class="btn" data-act="close-panel">Back</button>',
        '<div class="card vault-lock">' +
          '<div class="vault-emblem">' + icon('lock') + '</div>' +
          '<h3>Welcome back</h3>' +
          '<p>' + (v.count || 0) + ' login' + (v.count === 1 ? '' : 's') + ' sealed in this vault.</p>' +
          (vaultError ? '<p class="extension-error" style="margin:0 0 10px">' + esc(vaultError) + '</p>' : '') +
          '<form class="vault-form" data-act="vault-unlock">' +
            '<input class="field" type="password" name="password" placeholder="Master password" autocomplete="current-password" required>' +
            '<button class="btn primary" type="submit">Unlock</button>' +
          '</form>' +
          '<div class="vault-note">' + icon('clock') + ' Auto-locks after ' + (v.autolock_minutes || 5) + ' minutes idle</div>' +
        '</div>');
    }

    return panelShell('vault', 'Vault', 'Your <em>vault</em>',
      'Passwords stay sealed on disk and are copied only when you ask.',
      '<button class="btn" data-act="vault-add">' + icon('plus') + ' Add login</button><button class="btn" data-act="vault-export">' + icon('download') + ' Backup</button><button class="btn" data-act="vault-lock">Lock</button><button class="btn" data-act="close-panel">Back</button>',
      (activeTab() && activeTab().has_login ? '<div class="vault-note">' + icon('info') + ' Login form detected on this page. Copy a password, then paste it in.</div>' : '') +
      '<div class="card"><div class="card-pad" style="padding-bottom:8px">' +
        '<div class="vault-toolbar"><input class="field" data-search="vault" placeholder="Search titles, usernames or sites" value="' + esc(vaultQuery) + '" spellcheck="false">' +
        '<span class="section-note" id="vault-count">' + fmtNum(vaultEntries.length) + ' logins</span>' +
        '<button class="btn btn-sm" data-act="vault-generate-open">' + icon('sparkle') + ' Generator</button></div>' +
      '</div><div class="vault-list" id="vault-rows">' + vaultRowsHTML() + '</div></div>');
  }

  function vaultRowsHTML() {
    var query = vaultQuery.trim().toLowerCase();
    var rows = vaultEntries.filter(function (e) {
      return !query || (e.title || '').toLowerCase().indexOf(query) >= 0 || (e.username || '').toLowerCase().indexOf(query) >= 0 || (e.url || '').toLowerCase().indexOf(query) >= 0;
    });
    if (!rows.length) return emptyState('key', query ? 'Nothing matches' : 'No logins yet', query ? 'Try the site name or username.' : 'Add a login, then copy its password when you reach the site.');
    return rows.map(function (e) {
      return '<div class="vault-entry"><span class="site-tile">' + esc(initials(e.title || hostOf(e.url))) + '</span>' +
        '<div class="list-copy"><strong>' + esc(e.title) + '</strong><small>' + esc(e.username || 'no username') + (e.url ? ' · ' + esc(hostOf(e.url) || e.url) : '') + '</small></div>' +
        '<div class="vault-actions">' +
          '<button class="icon-btn-sm" data-vault-copy="' + esc(e.id) + '" title="Copy password" aria-label="Copy password">' + icon('copy') + '</button>' +
          '<button class="icon-btn-sm" data-vault-edit="' + esc(e.id) + '" title="Edit" aria-label="Edit">' + icon('edit') + '</button>' +
          '<button class="icon-btn-sm" data-vault-delete="' + esc(e.id) + '" title="Delete" aria-label="Delete">' + icon('trash') + '</button>' +
        '</div></div>';
    }).join('');
  }

  function updateVaultRows() {
    var rows = $('#vault-rows');
    if (rows) rows.innerHTML = vaultRowsHTML();
    var count = $('#vault-count');
    if (count) count.textContent = fmtNum(vaultEntries.length) + ' logins';
  }

  /* ---------- Extensions ---------- */

  async function renderExtensions() {
    var data = await quiet('extensions_list');
    if (!S || S.panel !== 'extensions') return;
    extData = (data && data.extensions) || S.extensions || [];
    $('#surface').innerHTML = extensionsHTML();
  }

  function extensionsHTML() {
    var cards = extData.map(function (ext) {
      return '<div class="card extension-card">' +
        '<div class="extension-top"><span class="extension-mark">' + esc((ext.name || 'P').charAt(0).toUpperCase()) + '</span>' +
          '<div class="extension-copy"><strong>' + esc(ext.name) + '</strong><small>v' + esc(ext.version || '0.0.0') + ' · ' + (ext.builtin ? 'bundled' : 'installed') + (ext.author ? ' · ' + esc(ext.author) : '') + '</small></div>' +
          '<button class="toggle' + (ext.enabled ? ' on' : '') + '" data-ext="' + esc(ext.id) + '" role="switch" aria-checked="' + (!!ext.enabled) + '" aria-label="' + esc(ext.name) + '"></button>' +
        '</div>' +
        '<p>' + esc(ext.description || 'No description.') + '</p>' +
        (ext.error ? '<div class="extension-error">' + esc(ext.error) + '</div>' : '') +
        '<div class="extension-foot"><span class="section-note">' + (ext.matches || []).length + ' site pattern' + ((ext.matches || []).length === 1 ? '' : 's') + '</span>' +
          '<div class="row-control">' +
            (ext.has_panel ? '<button class="btn btn-sm" data-ext-panel="' + esc(ext.id) + '">Panel</button>' : '') +
            (!ext.builtin ? '<button class="btn btn-sm danger" data-ext-remove="' + esc(ext.id) + '">Remove</button>' : '') +
          '</div>' +
        '</div></div>';
    }).join('');

    return panelShell('extensions', 'Extensions', 'Small tools,<br><em>locally kept</em>',
      'Poetry extensions are folders with a manifest, optional content scripts and an optional toolbar panel. They never phone home.',
      '<button class="btn" data-act="extensions-reload">' + icon('reset') + ' Reload</button><button class="btn primary" data-act="extensions-install">' + icon('plus') + ' Install folder</button><button class="btn" data-act="close-panel">Back</button>',
      '<div class="card card-pad" style="margin-bottom:12px"><p class="form-note" style="margin:0">Manifest v1 fields: <span class="mono">name, version, description, author, matches, content_scripts, rules, toolbar</span>. Content scripts run inside page webviews. Shields rules are merged on toggle.</p></div>' +
      (extData.length ? '<div class="extension-grid">' + cards + '</div>' : emptyState('grid', 'No extensions', 'Install a folder with a manifest.json to begin.')));
  }

  /* ---------- About ---------- */

  async function renderAbout() {
    var info = await quiet('app_info');
    if (!S || S.panel !== 'about') return;
    if (info) appInfo = info;
    var facts = [
      ['Version', (info && info.version) || APP_VERSION],
      ['Rendering', 'WebView2 on Windows · WebKitGTK on Linux'],
      ['Shell', 'Rust + Tauri 2 · one live webview per tab'],
      ['Shields', 'adblock 0.13 (Brave) · EasyList · EasyPrivacy · Poetry Base'],
      ['Vault', 'Argon2id + XChaCha20-Poly1305 · local file'],
      ['Search', 'Brave Search by default · +ai reveals the summary'],
      ['Profile', (info && info.profile) || (S.profile || '')]
    ].map(function (row) {
      return '<div class="row"><div class="row-copy"><strong>' + esc(row[0]) + '</strong><small style="word-break:break-word">' + esc(row[1]) + '</small></div></div>';
    }).join('');

    var shortcuts = [
      ['New tab', 'Ctrl T'], ['Close tab', 'Ctrl W'], ['Address bar', 'Ctrl L'], ['Bookmark', 'Ctrl D'],
      ['History', 'Ctrl H'], ['Bookmarks', 'Ctrl Shift O'], ['Settings', 'Ctrl ,'], ['Shields', 'Ctrl Shift S'],
      ['Reload', 'Ctrl R'], ['Back / forward', 'Alt ← →'], ['Zoom', 'Ctrl + / − / 0']
    ].map(function (r) {
      return '<div class="row"><div class="row-copy"><strong>' + esc(r[0]) + '</strong></div><kbd class="kbd">' + esc(r[1]) + '</kbd></div>';
    }).join('');

    $('#surface').innerHTML = panelShell('about', 'About', 'Poetry,<br><em>in short</em>',
      'A browser that treats the internet like a place to read, not a place to be sold.',
      '<button class="btn" data-act="close-panel">Back</button>',
      '<div class="about-hero"><h2 class="wordmark" style="font-size:clamp(54px,8vw,92px);margin:0">Poet<em>ry</em></h2>' +
      '<p class="tagline" style="margin-left:0;text-align:left">Named for the hex it is built around: <span class="mono">#540569</span>. 48 palettes, three speeds, one quiet vault, and Shields that start on.</p></div>' +
      '<div class="card card-pad" style="margin-top:18px">' + facts + '</div>' +
      '<div class="card card-pad" style="margin-top:10px"><div class="section-head"><h2 class="section-title" style="font-size:18px">Keyboard</h2><span class="section-note">chrome shortcuts</span></div>' + shortcuts + '</div>' +
      '<div class="credit-grid" style="margin-top:12px">' +
        '<div class="card card-pad"><div class="section-note">Standing on</div><p class="form-note" style="margin-top:6px">Tauri, WebView2, WebKitGTK, the adblock crate, EasyList and EasyPrivacy. Poetry is a shell around excellent open work.</p></div>' +
        '<div class="card card-pad"><div class="section-note">Privacy</div><p class="form-note" style="margin-top:6px">No account, no telemetry, no cloud. History, bookmarks, filters and the vault live in the profile folder shown above.</p></div>' +
        '<div class="card card-pad"><div class="section-note">Licence</div><p class="form-note" style="margin-top:6px">Beta software. Page rendering and filter lists keep their own licences; see the notices beside the Poetry binary.</p></div>' +
      '</div>');
  }

  /* ---------- Modals ---------- */

  function modalShell(title, sub, body, foot) {
    return '<div class="modal" role="dialog" aria-modal="true" aria-label="' + esc(title) + '">' +
      '<div class="modal-head"><div><h3>' + esc(title) + '</h3>' + (sub ? '<p>' + esc(sub) + '</p>' : '') + '</div>' +
      '<button class="icon-btn-sm" data-close-modal aria-label="Close">' + icon('close') + '</button></div>' +
      '<div class="modal-body">' + body + '</div>' +
      (foot ? '<div class="modal-foot">' + foot + '</div>' : '') + '</div>';
  }

  function openModal(html, onClose) {
    modalOnClose = onClose || null;
    var root = $('#modal-root');
    root.innerHTML = html;
    root.classList.add('open');
    var first = root.querySelector('input:not([type=color]):not([type=hidden]), textarea, button');
    if (first) setTimeout(function () { try { first.focus(); } catch (e) {} }, 40);
  }

  function closeModal(result) {
    var root = $('#modal-root');
    if (!root.classList.contains('open')) return;
    root.classList.remove('open');
    root.innerHTML = '';
    var cb = modalOnClose;
    modalOnClose = null;
    if (confirmResolve) {
      var resolve = confirmResolve;
      confirmResolve = null;
      resolve(false);
    }
    if (cb) cb(result);
  }

  function confirmAction(opts) {
    return new Promise(function (resolve) {
      confirmResolve = resolve;
      openModal(modalShell(opts.title, opts.sub || '', '<p class="form-note" style="margin:0;font-size:11px;line-height:1.6">' + esc(opts.body || '') + '</p>',
        '<button class="btn ghost" data-modal-cancel>Cancel</button><button class="btn ' + (opts.danger ? 'danger' : 'primary') + '" data-modal-confirm>' + esc(opts.confirm || 'Confirm') + '</button>'));
    });
  }

  function settleConfirm(value) {
    var resolve = confirmResolve;
    confirmResolve = null;
    closeModal();
    if (resolve) resolve(value);
  }

  function openVaultEditor(entry) {
    editorEntry = entry || null;
    var editing = !!entry;
    var body = '<form class="form-grid" data-act="vault-save">' +
      '<input type="hidden" name="id" value="' + esc(editing ? entry.id : '') + '">' +
      '<label>Title<input class="field" name="title" value="' + esc(editing ? entry.title : '') + '" placeholder="GitHub" required maxlength="120"></label>' +
      '<label>Username or email<input class="field" name="username" value="' + esc(editing ? entry.username : '') + '" placeholder="you@example.com" maxlength="200"></label>' +
      '<label>Password<div style="display:flex;gap:6px"><input class="field" id="vault-password" type="password" name="password" placeholder="' + (editing ? 'Leave blank to keep the current password' : 'Password') + '" autocomplete="new-password" style="flex:1"><button class="btn" type="button" data-act="vault-toggle-password" title="Show password" aria-label="Show password">' + icon('eye') + '</button><button class="btn" type="button" data-act="vault-generate" title="Generate a password">' + icon('sparkle') + '</button></div>' +
      '<div class="strength" id="vault-strength"><i></i><i></i><i></i><i></i></div></label>' +
      '<label>Site URL<input class="field" name="url" value="' + esc(editing ? entry.url : '') + '" placeholder="https://github.com" maxlength="400"></label>' +
      '<label>Notes<textarea class="field" name="notes" rows="2" maxlength="3000">' + esc(editing ? entry.notes : '') + '</textarea></label>' +
      '</form>';
    var foot = '<button class="btn ghost" data-close-modal>Cancel</button><button class="btn primary" data-act="vault-save-submit">' + (editing ? 'Save changes' : 'Add login') + '</button>';
    openModal(modalShell(editing ? 'Edit login' : 'New login', editing ? 'The old password stays unless you type a new one.' : 'Only the title and password are required.', body, foot));
    if (!editing) prefillGeneratedPassword();
    else updateStrength();
  }

  async function prefillGeneratedPassword() {
    var input = $('#vault-password');
    if (!input || input.value) return;
    var data = await quiet('vault_generate', { len: 20, symbols: true });
    if (data && data.password && input && !input.value) {
      input.value = data.password;
      input.type = 'text';
      updateStrength();
    }
  }

  function strengthScore(password) {
    var pw = String(password || '');
    var score = 0;
    if (pw.length >= 8) score++;
    if (pw.length >= 14) score++;
    if (/[a-z]/.test(pw) && /[A-Z]/.test(pw)) score++;
    if (/\d/.test(pw) && /[^A-Za-z0-9]/.test(pw)) score++;
    return score;
  }

  function updateStrength() {
    var meter = $('#vault-strength');
    var input = $('#vault-password');
    if (!meter || !input) return;
    var score = strengthScore(input.value);
    $$('i', meter).forEach(function (bar, index) { bar.classList.toggle('on', index < score); });
  }

  function openGenerator() {
    var body = '<p class="form-note" style="margin:0 0 10px">Generated locally with the operating system\'s random source. Nothing is stored until you save it.</p>' +
      '<div class="form-grid"><label>Length<div class="slider"><input type="range" min="12" max="48" step="1" value="24" id="gen-len" style="--fill:33%"><output id="gen-len-out">24</output></div></label>' +
      '<label>Symbols<button class="toggle on" id="gen-symbols" role="switch" aria-checked="true" type="button"></button></label>' +
      '<input class="field mono" id="gen-value" readonly value=""></div>';
    var foot = '<button class="btn ghost" data-close-modal>Close</button><button class="btn" data-act="gen-copy">' + icon('copy') + ' Copy</button><button class="btn primary" data-act="gen-again">Generate again</button>';
    openModal(modalShell('Password generator', 'A fresh random password for anything.', body, foot));
    regeneratePassword();
  }

  async function regeneratePassword() {
    var len = Number($('#gen-len') && $('#gen-len').value) || 24;
    var symbols = $('#gen-symbols') ? $('#gen-symbols').classList.contains('on') : true;
    var data = await quiet('vault_generate', { len: len, symbols: symbols });
    var field = $('#gen-value');
    if (field && data && data.password) field.value = data.password;
  }

  /* ---------- Surface events ---------- */

  function openPanel(name) {
    if (!S) return;
    if (S.panel === name && name !== 'settings') return void act('close_panel');
    return void act('set_panel', { panel: name });
  }

  function navigate(input) {
    if (!input || !String(input).trim()) return;
    return void act('navigate', { input: String(input).trim() });
  }

  function applySetting(key, value) {
    if (S && S.settings) S.settings[key] = value;
    applySettingsVisuals(S.settings || {});
    return act('set_setting', { key: key, value: value });
  }

  function applyWallpaperSetting(patch) {
    var current = (S && S.settings && S.settings.wallpaper) || {};
    var next = Object.assign({}, current, patch);
    if (S && S.settings) S.settings.wallpaper = next;
    applyWallpaper(next);
    return act('set_setting', { key: 'wallpaper', value: next });
  }

  function markActive(selector, attr, value) {
    $$(selector).forEach(function (el) { el.classList.toggle('active', el.dataset[attr] === value); });
  }

  function syncSettingsNav() {
    if (!S || S.panel !== 'settings') return;
    var sections = $$('.settings-section');
    if (!sections.length) return;
    var surface = $('#surface');
    var edge = surface.getBoundingClientRect().top + 42;
    var active = sections[0];
    sections.forEach(function (section) {
      if (section.getBoundingClientRect().top <= edge) active = section;
    });
    var id = (active.id || '').replace(/^sec-/, '');
    $$('.settings-nav button').forEach(function (button) {
      button.classList.toggle('active', button.dataset.scroll === id);
    });
  }

  async function customApply() {
    var primary = $('[data-color="primary"]');
    var secondary = $('[data-color="secondary"]');
    var accent = $('[data-color="accent"]');
    var background = $('[data-color="background"]');
    var colors = {
      primary: primary ? primary.value : DEFAULT_COMBO.c1,
      secondary: secondary ? secondary.value : DEFAULT_COMBO.c2,
      accent: accent ? accent.value : DEFAULT_COMBO.c3,
      background: background ? background.value : DEFAULT_COMBO.bg
    };
    if (!hexOk(colors.primary) || !hexOk(colors.secondary) || !hexOk(colors.accent) || !hexOk(colors.background)) {
      return toast('Those colour values are not valid hex.', 'error');
    }
    if (S && S.settings) {
      S.settings.custom_colors = colors;
      S.settings.combo = 'custom';
    }
    applySettingsVisuals((S && S.settings) || {});
    await act('set_setting', { key: 'custom_colors', value: colors });
    await act('set_setting', { key: 'combo', value: 'custom' });
    markActive('.combo', 'combo', '__custom__');
    toast('Custom colours applied.', 'success');
  }

  async function saveSearch() {
    var field = $('#search-template');
    if (!field) return;
    var value = field.value.trim();
    if (value.indexOf('%s') < 0) return toast('The search URL must contain %s.', 'error');
    await applySetting('search_engine', value);
    toast('Search engine saved.', 'success');
  }

  async function addShieldRule(form) {
    var input = form.querySelector('input[name="rule"]');
    var rule = input ? input.value.trim() : '';
    if (!rule) return;
    var res = await act('shields_add_rule', { rule: rule });
    if (res) {
      if (input) input.value = '';
      toast('Rule added.', 'success');
      refreshShields();
    }
  }

  async function submitVault(form) {
    var name = form.dataset.act;
    var data = {};
    $$('input, textarea', form).forEach(function (field) { data[field.name] = field.value; });
    if (name === 'vault-create') {
      if (data.password !== data.confirm) {
        vaultError = 'The two passwords do not match.';
        return renderVault();
      }
      if ((data.password || '').length < 8) {
        vaultError = 'Use at least eight characters.';
        return renderVault();
      }
      vaultError = '';
      var created = await act('vault_create', { password: data.password });
      if (created) {
        toast('Vault created. Keep that master password safe.', 'success');
        renderVault();
      }
      return;
    }
    if (name === 'vault-unlock') {
      vaultError = '';
      try {
        await call('vault_unlock', { password: data.password || '' });
        toast('Vault unlocked.');
        renderVault();
      } catch (err) {
        vaultError = errorText(err);
        renderVault();
      }
    }
  }

  async function saveVaultEditor() {
    var form = $('form[data-act="vault-save"]');
    if (!form) return;
    var fields = {};
    $$('input, textarea', form).forEach(function (field) { fields[field.name] = field.value; });
    var title = (fields.title || '').trim();
    if (!title) return toast('Give this login a title.', 'error');
    if (!editorEntry) {
      if (!fields.password) return toast('A password is required.', 'error');
      var added = await act('vault_add', { title: title, username: fields.username || '', password: fields.password, url: fields.url || '', notes: fields.notes || '' });
      if (added) {
        closeModal();
        toast('Login saved.', 'success');
        renderVault();
      }
      return;
    }
    var saved = await act('vault_update', {
      id: editorEntry.id,
      title: title,
      username: fields.username || '',
      password: fields.password ? fields.password : null,
      url: fields.url || '',
      notes: fields.notes || ''
    });
    if (saved) {
      closeModal();
      toast('Login updated.', 'success');
      renderVault();
    }
  }

  /* ---------- Click handling ---------- */

  async function onClick(event) {
    var target = event.target;

    var closeTab = target.closest('[data-close-tab]');
    if (closeTab) {
      event.stopPropagation();
      act('close_tab', { id: Number(closeTab.dataset.closeTab) });
      return;
    }
    var tabEl = target.closest('[data-tab]');
    if (tabEl && !target.closest('.tab-close')) {
      act('switch_tab', { id: Number(tabEl.dataset.tab) });
      return;
    }

    var hint = target.closest('[data-nt-hint]');
    if (hint) {
      var field = $('#nt-input');
      if (field) {
        field.value = hint.dataset.ntHint || '';
        field.focus();
      }
      return;
    }

    var nav = target.closest('[data-nav]');
    if (nav) {
      event.preventDefault();
      navigate(nav.dataset.nav);
      return;
    }

    var toggle = target.closest('.toggle');
    if (toggle) {
      var on = !toggle.classList.contains('on');
      toggle.classList.toggle('on', on);
      toggle.setAttribute('aria-checked', String(on));

      if (toggle.dataset.setting) {
        applySetting(toggle.dataset.setting, on);
        return;
      }
      if (toggle.dataset.nt) {
        var nt = Object.assign({}, (S.settings && S.settings.newtab) || {}, {});
        nt[toggle.dataset.nt] = on;
        if (S.settings) S.settings.newtab = nt;
        act('set_setting', { key: 'newtab', value: nt });
        return;
      }
      if (toggle.dataset.list) {
        var res = await act('shields_set_list', { id: toggle.dataset.list, enabled: on });
        if (res && shieldData) {
          shieldData.lists = res.lists || shieldData.lists;
        } else if (!res) {
          toggle.classList.toggle('on', !on);
        }
        return;
      }
      if (toggle.dataset.ext) {
        var ext = await act('extensions_toggle', { id: toggle.dataset.ext, enabled: on });
        if (!ext) toggle.classList.toggle('on', !on);
        else extData = extData.map(function (x) { return x.id === toggle.dataset.ext ? Object.assign({}, x, { enabled: on }) : x; });
        return;
      }
      if (toggle.dataset.wallPause) {
        applyWallpaperSetting({ paused: on });
        return;
      }
      if (toggle.id === 'gen-symbols') {
        regeneratePassword();
        return;
      }
      return;
    }

    var modeEl = target.closest('[data-mode]');
    if (modeEl) {
      var mode = modeEl.dataset.mode;
      if (S && S.settings) S.settings.mode = mode;
      renderToolbar();
      markActive('[data-mode]', 'mode', mode);
      var modeRes = await act('set_mode', { mode: mode });
      if (modeRes) toast('Performance mode: ' + cap(mode) + '.');
      return;
    }

    var themeEl = target.closest('[data-theme]');
    if (themeEl) {
      event.preventDefault();
      var theme = themeEl.dataset.theme;
      if (S && S.settings) S.settings.theme = theme;
      applySettingsVisuals(S.settings || {});
      markActive('[data-theme]', 'theme', theme);
      act('set_setting', { key: 'theme', value: theme });
      return;
    }

    var comboEl = target.closest('[data-combo]');
    if (comboEl) {
      event.preventDefault();
      var combo = comboEl.dataset.combo;
      if (S && S.settings) S.settings.combo = combo;
      applySettingsVisuals(S.settings || {});
      markActive('.combo', 'combo', combo);
      await act('set_setting', { key: 'combo', value: combo });
      return;
    }

    var wallEl = target.closest('[data-wall]');
    if (wallEl) {
      event.preventDefault();
      var wallKind = wallEl.dataset.wall;
      var current = (S.settings && S.settings.wallpaper) || {};
      var next = {
        kind: wallKind,
        path: (wallKind === 'image' || wallKind === 'video') ? current.path || null : null,
        fit: current.fit || 'cover',
        dim: current.dim == null ? 0.28 : current.dim,
        blur: current.blur || 0,
        paused: false
      };
      if (S.settings) S.settings.wallpaper = next;
      applyWallpaper(next);
      $$('.wall-choice').forEach(function (el) { el.classList.toggle('active', el.dataset.wall === wallKind); });
      await act('set_setting', { key: 'wallpaper', value: next });
      return;
    }

    var scrollEl = target.closest('[data-scroll]');
    if (scrollEl) {
      var section = document.getElementById('sec-' + scrollEl.dataset.scroll);
      if (section) section.scrollIntoView({ behavior: 'smooth', block: 'start' });
      $$('.settings-nav button').forEach(function (el) { el.classList.toggle('active', el === scrollEl); });
      return;
    }

    var panelEl = target.closest('[data-panel]');
    if (panelEl) {
      event.preventDefault();
      openPanel(panelEl.dataset.panel);
      return;
    }

    var historyRemove = target.closest('[data-history-remove]');
    if (historyRemove) {
      var url = historyRemove.dataset.historyRemove;
      var removed = await act('history_remove', { url: url });
      if (removed) {
        historyEntries = historyEntries.filter(function (e) { return e.url !== url; });
        updateHistoryRows();
      }
      return;
    }

    var bookmarkRemove = target.closest('[data-bookmark-remove]');
    if (bookmarkRemove) {
      var bURL = bookmarkRemove.dataset.bookmarkRemove;
      var bRemoved = await act('bookmark_remove', { url: bURL });
      if (bRemoved) {
        if (S) S.bookmarks = (S.bookmarks || []).filter(function (b) { return b.url !== bURL; });
        renderBookmarkRows();
        renderBookmarksBar();
        renderToolbar();
      }
      return;
    }

    var allowRemove = target.closest('[data-allow-remove]');
    if (allowRemove) {
      var allowRes = await act('shields_allow_remove', { host: allowRemove.dataset.allowRemove });
      if (allowRes) refreshShields();
      return;
    }

    var vaultCopy = target.closest('[data-vault-copy]');
    if (vaultCopy) return void act('vault_copy', { id: vaultCopy.dataset.vaultCopy });
    var vaultEdit = target.closest('[data-vault-edit]');
    if (vaultEdit) {
      var entry = vaultEntries.filter(function (e) { return e.id === vaultEdit.dataset.vaultEdit; })[0];
      if (entry) openVaultEditor(entry);
      return;
    }
    var vaultDelete = target.closest('[data-vault-delete]');
    if (vaultDelete) {
      var id = vaultDelete.dataset.vaultDelete;
      var entry2 = vaultEntries.filter(function (e) { return e.id === id; })[0];
      var ok = await confirmAction({ title: 'Delete this login?', body: (entry2 ? entry2.title : 'This login') + ' will be removed from the vault. This cannot be undone.', confirm: 'Delete', danger: true });
      if (ok) {
        var deleted = await act('vault_delete', { id: id });
        if (deleted) {
          vaultEntries = vaultEntries.filter(function (e) { return e.id !== id; });
          updateVaultRows();
          toast('Login deleted.');
        }
      }
      return;
    }

    var extPanel = target.closest('[data-ext-panel]');
    if (extPanel) {
      var panelData = await act('extensions_panel', { id: extPanel.dataset.extPanel });
      if (panelData) {
        openModal(modalShell(panelData.name || 'Extension', 'Local extension panel', '<div class="ext-panel">' + (panelData.html || '') + '</div>', '<button class="btn" data-close-modal>Close</button>'));
      }
      return;
    }
    var extRemove = target.closest('[data-ext-remove]');
    if (extRemove) {
      var extId = extRemove.dataset.extRemove;
      var ext = extData.filter(function (x) { return x.id === extId; })[0];
      var sure = await confirmAction({ title: 'Remove this extension?', body: (ext ? ext.name : 'The extension') + ' and its folder will be removed from the profile.', confirm: 'Remove', danger: true });
      if (sure) {
        var gone = await act('extensions_remove', { id: extId });
        if (gone) {
          extData = extData.filter(function (x) { return x.id !== extId; });
          renderExtensions();
        }
      }
      return;
    }

    var closeModalBtn = target.closest('[data-close-modal]');
    if (closeModalBtn) return closeModal();
    var cancelModal = target.closest('[data-modal-cancel]');
    if (cancelModal) return settleConfirm(false);
    var confirmBtn = target.closest('[data-modal-confirm]');
    if (confirmBtn) return settleConfirm(true);

    var actEl = target.closest('[data-act]');
    if (!actEl) return;
    var action = actEl.dataset.act;

    switch (action) {
      case 'close-panel': act('close_panel'); break;
      case 'new-tab': act('new_tab'); break;
      case 'toggle-bookmarks': act('toggle_bookmarks_bar'); break;
      case 'zoom-in': act('zoom_in'); break;
      case 'zoom-out': act('zoom_out'); break;
      case 'zoom-reset': act('zoom_reset'); break;
      case 'quit':
        if (LIVE) {
          var quit = await confirmAction({ title: 'Quit Poetry?', body: 'Your tabs are saved and will reopen next time.', confirm: 'Quit' });
          if (quit) act('quit');
        } else {
          toast('The preview cannot quit the desktop app.');
        }
        break;
      case 'bookmark-current':
        await act('bookmark_current');
        renderToolbar();
        break;
      case 'toggle-bookmarks-bar':
        act('toggle_bookmarks_bar');
        break;
      case 'settings-reset': {
        var reset = await confirmAction({ title: 'Reset every setting?', body: 'Theme, colours, wallpaper, search, modes and lists return to their defaults. History, bookmarks and the vault are untouched.', confirm: 'Reset settings', danger: true });
        if (reset) {
          var resetResult = await act('set_setting', { key: 'reset', value: true });
          if (resetResult && resetResult.settings) S.settings = resetResult.settings;
          applySettingsVisuals((S && S.settings) || {});
          renderSettings();
          toast('Settings reset.');
        }
        break;
      }
      case 'apply-custom': customApply(); break;
      case 'save-search': saveSearch(); break;
      case 'save-custom-css': {
        var cssField = $('#custom-css');
        if (cssField) {
          await applySetting('custom_css', cssField.value);
          toast('Custom CSS saved. Reload pages to see it.');
        }
        break;
      }
      case 'choose-wallpaper': {
        var picked = await act('choose_wallpaper');
        if (picked && picked.ok) {
          var settled = await quiet('bootstrap');
          if (settled) applyState(settled);
          renderSettings();
        }
        break;
      }
      case 'wall-clear': {
        await act('clear_wallpaper');
        if (S && S.settings) S.settings.wallpaper = { kind: 'aurora', path: null, fit: 'cover', dim: 0.28, blur: 0, paused: false };
        applyWallpaper((S.settings && S.settings.wallpaper) || { kind: 'aurora' });
        renderSettings();
        toast('Wallpaper reset.');
        break;
      }
      case 'history-clear': {
        var clear = await confirmAction({ title: 'Clear all history?', body: 'Every stored visit is removed from this profile. Bookmarks are not affected.', confirm: 'Clear history', danger: true });
        if (clear) {
          await act('history_clear');
          historyEntries = [];
          updateHistoryRows();
          toast('History cleared.');
        }
        break;
      }
      case 'shields-rebuild': {
        var rebuilt = await act('shields_rebuild');
        if (rebuilt) { toast('Filter engine rebuilt.', 'success'); refreshShields(); }
        break;
      }
      case 'shields-import': {
        var imported = await act('shields_import');
        if (imported && imported.ok) { toast('Filter list imported.', 'success'); refreshShields(); }
        break;
      }
      case 'shield-global': {
        var enable = !(shieldData ? shieldData.enabled : (S.shield && S.shield.enabled));
        var toggled = await act('shields_toggle', { enabled: enable });
        if (toggled) { toast(enable ? 'Shields are on.' : 'Shields are off.'); refreshShields(); }
        break;
      }
      case 'shield-site': {
        var allow = !(shieldData ? shieldData.allowed : false);
        var siteRes = await act('shields_site_toggle', { allowed: allow });
        if (siteRes) { toast(allow ? 'Shields paused on this site.' : 'Shields resumed on this site.'); refreshShields(); }
        break;
      }
      case 'shield-pick':
        await act('close_panel');
        await act('shields_pick');
        break;
      case 'vault-add': openVaultEditor(null); break;
      case 'vault-lock':
        await act('vault_lock');
        vaultEntries = [];
        vaultError = '';
        renderVault();
        break;
      case 'vault-export': act('vault_export'); break;
      case 'vault-generate-open': openGenerator(); break;
      case 'vault-generate': {
        var generated = await quiet('vault_generate', { len: 20, symbols: true });
        if (generated && generated.password) {
          var pw = $('#vault-password');
          if (pw) { pw.value = generated.password; pw.type = 'text'; updateStrength(); }
        }
        break;
      }
      case 'vault-toggle-password': {
        var field = $('#vault-password');
        if (field) {
          var showing = field.type === 'text';
          field.type = showing ? 'password' : 'text';
          actEl.innerHTML = icon(showing ? 'eye' : 'lock');
          actEl.title = showing ? 'Show password' : 'Hide password';
        }
        break;
      }
      case 'vault-save-submit': saveVaultEditor(); break;
      case 'extensions-install': {
        var installed = await act('extensions_install');
        if (installed && installed.ok) renderExtensions();
        break;
      }
      case 'extensions-reload': {
        var reloaded = await act('extensions_reload');
        if (reloaded) { toast('Extensions reloaded.'); renderExtensions(); }
        break;
      }
      case 'open-profile': act('open_profile'); break;
      case 'gen-again': regeneratePassword(); break;
      case 'gen-copy': {
        var value = $('#gen-value');
        if (value && value.value && navigator.clipboard) {
          try { await navigator.clipboard.writeText(value.value); toast('Password copied.', 'success'); } catch (e) { toast('Could not copy automatically.', 'error'); }
        }
        break;
      }
      default: break;
    }
  }

  /* ---------- Input / change ---------- */

  function onInput(event) {
    var target = event.target;

    if (target.matches('[data-search="history"]')) {
      historyQuery = target.value;
      updateHistoryRows();
      return;
    }
    if (target.matches('[data-search="bookmarks"]')) {
      bookmarkQuery = target.value;
      renderBookmarkRows();
      return;
    }
    if (target.matches('[data-search="vault"]')) {
      vaultQuery = target.value;
      updateVaultRows();
      return;
    }
    if (target.matches('[data-slider]')) {
      var input = target;
      var min = Number(input.min);
      var max = Number(input.max);
      var value = Number(input.value);
      var pct = max === min ? 0 : ((value - min) / (max - min)) * 100;
      input.style.setProperty('--fill', Math.max(0, Math.min(100, pct)) + '%');
      var out = input.parentElement.querySelector('output');
      if (out) {
        var key = input.dataset.slider;
        if (key === 'wall_dim') out.textContent = Math.round(value * 100) + '%';
        else if (key === 'wall_blur') out.textContent = Math.round(value) + 'px';
        else if (key === 'radius') out.textContent = Math.round(value) + 'px';
        else if (key === 'font_scale') out.textContent = Math.round(value * 100) + '%';
        else out.textContent = String(value);
      }
      if (input.dataset.slider === 'wall_dim') {
        document.documentElement.style.setProperty('--wall-dim', String(value));
      }
      if (input.dataset.slider === 'wall_blur') {
        document.documentElement.style.setProperty('--wall-blur', value + 'px');
      }
      return;
    }
    if (target.matches('[data-color]')) {
      var label = target.parentElement.querySelector('span');
      if (label) label.textContent = String(target.value).toUpperCase();
      return;
    }
    if (target.id === 'vault-password') {
      updateStrength();
      return;
    }
    if (target.id === 'gen-len') {
      var output = $('#gen-len-out');
      if (output) output.textContent = target.value;
      return;
    }
    if (target.id === 'url-input') {
      var badge = $('#ai-badge');
      if (badge) badge.hidden = !/(^|\s)\+ai(\s|$)/i.test(target.value);
      return;
    }
  }

  function onChange(event) {
    var target = event.target;
    if (target.matches('[data-slider]')) {
      var key = target.dataset.slider;
      var value = Number(target.value);
      if (key === 'radius') applySetting('radius', value);
      else if (key === 'font_scale') applySetting('font_scale', value);
      else if (key === 'wall_dim') applyWallpaperSetting({ dim: value });
      else if (key === 'wall_blur') applyWallpaperSetting({ blur: value });
      return;
    }
    if (target.matches('[data-select]')) {
      var name = target.dataset.select;
      if (name === 'density') applySetting('density', target.value);
      else if (name === 'tab_style') applySetting('tab_style', target.value);
      else if (name === 'autolock') applySetting('autolock_minutes', Number(target.value));
      else if (name === 'engine') {
        if (target.value === 'custom') {
          var field = $('#search-template');
          if (field) field.focus();
        } else {
          var engineField = $('#search-template');
          if (engineField) engineField.value = target.value;
          applySetting('search_engine', target.value);
        }
      }
      return;
    }
  }

  function onSubmit(event) {
    var form = event.target;
    var action = form.dataset.act;
    if (!action) return;
    event.preventDefault();

    if (action === 'nt-search') {
      var input = form.querySelector('input[name="q"]');
      navigate(input ? input.value : '');
      return;
    }
    if (action === 'shield-add-rule') {
      addShieldRule(form);
      return;
    }
    if (action === 'vault-create' || action === 'vault-unlock') {
      submitVault(form);
      return;
    }
    if (action === 'vault-save') saveVaultEditor();
  }

  /* ---------- Keyboard ---------- */

  function onKeyDown(event) {
    if (event.key === 'Escape') {
      if ($('#modal-root').classList.contains('open')) return closeModal();
      if (S && S.panel) return void act('close_panel');
      return;
    }
    if (event.target && (event.target.tagName === 'TEXTAREA' || event.target.tagName === 'SELECT')) return;

    var ctrl = event.ctrlKey || event.metaKey;
    var key = String(event.key || '').toLowerCase();

    if (ctrl && key === 'l') { event.preventDefault(); focusOmnibox(); return; }
    if (ctrl && key === 't') { event.preventDefault(); act('new_tab'); return; }
    if (ctrl && key === 'w') { event.preventDefault(); act('close_tab', { id: activeTab() ? activeTab().id : 0 }); return; }
    if (ctrl && key === 'r') { event.preventDefault(); act('reload'); return; }
    if (ctrl && key === 'd') { event.preventDefault(); act('bookmark_current'); return; }
    if (ctrl && key === 'h') { event.preventDefault(); openPanel('history'); return; }
    if (ctrl && key === ',') { event.preventDefault(); openPanel('settings'); return; }
    if (ctrl && event.shiftKey && key === 'o') { event.preventDefault(); openPanel('bookmarks'); return; }
    if (ctrl && event.shiftKey && key === 'b') { event.preventDefault(); act('toggle_bookmarks_bar'); return; }
    if (ctrl && event.shiftKey && key === 's') { event.preventDefault(); openPanel('shields'); return; }
    if (ctrl && event.shiftKey && key === 'e') { event.preventDefault(); openPanel('extensions'); return; }
    if (ctrl && (key === '+' || key === '=')) { event.preventDefault(); act('zoom_in'); return; }
    if (ctrl && key === '-') { event.preventDefault(); act('zoom_out'); return; }
    if (ctrl && key === '0') { event.preventDefault(); act('zoom_reset'); return; }
    if (event.altKey && event.key === 'ArrowLeft') { event.preventDefault(); act('back'); return; }
    if (event.altKey && event.key === 'ArrowRight') { event.preventDefault(); act('forward'); return; }
    if (event.key === 'F5') { event.preventDefault(); act('reload'); return; }
    if (ctrl && /^[1-8]$/.test(key)) {
      var index = Number(key) - 1;
      if (S.tabs[index]) { event.preventDefault(); act('switch_tab', { id: S.tabs[index].id }); }
      return;
    }
    if (ctrl && key === '9') {
      var last = S.tabs[S.tabs.length - 1];
      if (last) { event.preventDefault(); act('switch_tab', { id: last.id }); }
      return;
    }
  }

  function focusOmnibox() {
    var input = $('#url-input');
    if (!input) return;
    input.focus();
    input.select();
  }

  window.poetryFocusOmnibox = focusOmnibox;

  /* ---------- Tabs: drag, middle click ---------- */

  function onDragStart(event) {
    var tab = event.target.closest && event.target.closest('.tab');
    if (!tab) return;
    dragTabId = Number(tab.dataset.tab);
    try {
      event.dataTransfer.effectAllowed = 'move';
      event.dataTransfer.setData('text/plain', String(dragTabId));
    } catch (e) {}
    tab.classList.add('dragging');
  }

  function onDragEnd(event) {
    var tab = event.target.closest && event.target.closest('.tab');
    if (tab) tab.classList.remove('dragging');
  }

  function onDragOver(event) {
    if (!event.target.closest || !event.target.closest('.tab')) return;
    event.preventDefault();
    try { event.dataTransfer.dropEffect = 'move'; } catch (e) {}
  }

  function onDrop(event) {
    var tab = event.target.closest && event.target.closest('.tab');
    if (!tab || !dragTabId) return;
    event.preventDefault();
    var targetId = Number(tab.dataset.tab);
    var ids = (S.tabs || []).map(function (t) { return t.id; });
    var from = ids.indexOf(dragTabId);
    var to = ids.indexOf(targetId);
    if (from < 0 || to < 0 || from === to) return;
    ids.splice(from, 1);
    ids.splice(to, 0, dragTabId);
    act('reorder_tabs', { ids: ids });
    dragTabId = 0;
  }

  function onMouseAux(event) {
    if (event.button !== 1) return;
    var tab = event.target.closest && event.target.closest('.tab');
    if (tab) {
      event.preventDefault();
      act('close_tab', { id: Number(tab.dataset.tab) });
    }
  }

  /* ---------- Mock preview ---------- */

  var mock = null;
  var mockVaultEntries = [
    { id: 'v1', title: 'Brave Search', username: 'poetry@example.com', url: 'https://search.brave.com', notes: 'Primary search.', created: Date.now() - 90000000 },
    { id: 'v2', title: 'GitHub', username: 'welovepoetry', url: 'https://github.com', notes: '', created: Date.now() - 70000000 },
    { id: 'v3', title: 'Proton Mail', username: 'hello@poetry.dev', url: 'https://mail.proton.me', notes: 'Two-factor enabled.', created: Date.now() - 40000000 },
    { id: 'v4', title: 'Omarchy Forum', username: 'poetry', url: 'https://forum.omarchy.org', notes: '', created: Date.now() - 12000000 }
  ];

  var MOCK_SETTINGS = {
    theme: 'ink', combo: 'royal-violet', accent: '#540569', custom_colors: null,
    density: 'cozy', radius: 16, font_scale: 1, tab_style: 'soft', bookmarks_bar: false,
    motion: true, wallpaper: { kind: 'aurora', path: null, fit: 'cover', dim: 0.28, blur: 0, paused: false },
    newtab: { clock: true, greeting: true, search: true, top_sites: true, modes: true, shields: true, quote: true },
    search_engine: 'https://search.brave.com/search?q=%s', brave_ai_hidden: true,
    mode: 'normal', shields_enabled: true,
    shield_lists: { easylist: true, easyprivacy: true, 'poetry-base': true },
    autolock_minutes: 5, custom_css: '', proxy_enabled: true
  };

  var MOCK_LISTS = [
    { id: 'easylist', name: 'EasyList', description: 'The community-maintained base ad filter list.', enabled: true, builtin: true },
    { id: 'easyprivacy', name: 'EasyPrivacy', description: 'Tracking pixels, analytics and privacy-invasive scripts.', enabled: true, builtin: true },
    { id: 'poetry-base', name: 'Poetry Base', description: 'Extra ad, popup and annoyance rules curated for Poetry.', enabled: true, builtin: true }
  ];

  var MOCK_EXTENSIONS = [
    { id: 'poetry-clean', name: 'Poetry Clean', version: '1.0.0', description: 'Hides noisy promos, cookie walls and floating share bars on the sites you read most.', author: 'Poetry', enabled: true, builtin: true, error: null, has_panel: true, matches: ['*://*/*'] },
    { id: 'focus', name: 'Focus', version: '1.0.0', description: 'A quiet reading mode: dims everything but the article and hides autoplay video.', author: 'Poetry', enabled: true, builtin: true, error: null, has_panel: false, matches: ['*://*/*'] },
    { id: 'reading-time', name: 'Reading Time', version: '0.9.2', description: 'Adds a small estimate of how long a page will take to read.', author: 'Local', enabled: false, builtin: false, error: null, has_panel: false, matches: ['*://*/*'] }
  ];

  function mockTab(id, title, url, extra) {
    return Object.assign({
      id: id, title: title, url: url, input: url, loading: false, secure: /^https:/.test(url),
      favicon: null, suspended: false, has_login: false, allow_ai: false, can_back: false, can_forward: false,
      _hist: url ? [{ url: url, title: title }] : [], _i: 0
    }, extra || {});
  }

  function prepareMock() {
    var params = new URLSearchParams(location.search);
    mock = {
      version: APP_VERSION,
      profile: 'C:\\Users\\Poetry\\AppData\\Roaming\\Poetry',
      tabs: [mockTab(1, 'New tab', '')],
      active: 0,
      panel: null,
      full: true,
      newtab: true,
      window: { w: 1440, h: 900, chrome: 108, maximized: false },
      settings: JSON.parse(JSON.stringify(MOCK_SETTINGS)),
      mode: 'normal',
      shield: { enabled: true, allowed: false, site: '', site_blocked: 0, blocked: 18432, requests: 91230, proxy: 51234, lists: MOCK_LISTS.slice() },
      vault: { exists: true, unlocked: false, count: mockVaultEntries.length, autolock_minutes: 5, last_activity_ms: 0 },
      extensions: MOCK_EXTENSIONS.slice(),
      top_sites: DEFAULT_SITES.slice(),
      bookmarks: [
        { url: 'https://search.brave.com/', title: 'Brave Search', added: Date.now() - 8000000 },
        { url: 'https://github.com/', title: 'GitHub', added: Date.now() - 4000000 },
        { url: 'https://developer.mozilla.org/', title: 'MDN Web Docs', added: Date.now() - 900000 }
      ],
      history_count: 128
    };

    if (params.get('theme')) mock.settings.theme = params.get('theme');
    if (params.get('combo')) mock.settings.combo = params.get('combo');
    if (params.get('mode')) mock.settings.mode = params.get('mode');
    if (params.get('wall')) mock.settings.wallpaper.kind = params.get('wall');
    if (params.get('bookmarks') === '1') mock.settings.bookmarks_bar = true;
    if (params.get('vault') === 'unlocked') mock.vault.unlocked = true;
    if (params.get('tabstyle')) mock.settings.tab_style = params.get('tabstyle');
    if (params.get('motion') === '0') mock.settings.motion = false;

    var view = params.get('view') || 'newtab';
    if (view !== 'newtab') {
      mock.tabs = [mockTab(1, 'A quieter way to read the internet — Poetry Notes', 'https://poetry.example/notes/quiet-web', { loading: false })];
      mock.newtab = false;
      mock.shield.site = 'poetry.example';
      mock.shield.site_blocked = 6;
      if (view !== 'page') mock.panel = view;
    }
  }

  function mockEmit() {
    if (!mock) return;
    var tab = mock.tabs[mock.active] || mock.tabs[0];
    mock.newtab = !tab || !tab.url;
    mock.mode = mock.settings.mode;
    mock.shield.enabled = mock.settings.shields_enabled;
    mock.shield.site = tab ? hostOf(tab.url) : '';
    mock.shield.site_blocked = tab && tab.url ? (mock.shield.site_blocked || 0) : 0;
    mock.history_count = mockHistory.length;
    setTimeout(function () { applyState(mock); }, 0);
  }

  var mockHistory = [
    { url: 'https://search.brave.com/search?q=quiet+browsers', title: 'quiet browsers — Brave Search', time: Date.now() - 420000 },
    { url: 'https://github.com/tauri-apps/tauri', title: 'tauri-apps/tauri — GitHub', time: Date.now() - 1500000 },
    { url: 'https://developer.mozilla.org/en-US/docs/Web/CSS/color-mix', title: 'color-mix() — MDN', time: Date.now() - 3600000 },
    { url: 'https://en.wikipedia.org/wiki/WebKit', title: 'WebKit — Wikipedia', time: Date.now() - 7200000 },
    { url: 'https://www.youtube.com/watch?v=quiet', title: 'A quiet room — YouTube', time: Date.now() - 90000000 },
    { url: 'https://poetry.example/notes/quiet-web', title: 'A quieter way to read the internet — Poetry Notes', time: Date.now() - 172800000 }
  ];

  function mockResolve(input) {
    var text = String(input || '').trim();
    var allowAi = /(^|\s)\+ai(\s|$)/i.test(text);
    text = text.replace(/(^|\s)\+ai(\s|$)/gi, ' ').replace(/\s+/g, ' ').trim();
    if (/^https?:\/\//i.test(text)) return { url: text, allowAi: allowAi };
    if (/^[\w-]+(\.[\w-]+)+(\/.*)?$/.test(text)) return { url: 'https://' + text, allowAi: allowAi };
    return { url: 'https://search.brave.com/search?q=' + encodeURIComponent(text) + (allowAi ? '&poetry_ai=1' : ''), allowAi: allowAi };
  }

  function mockNavigate(input) {
    var resolved = mockResolve(input);
    var tab = mock.tabs[mock.active];
    tab.url = resolved.url;
    tab.input = input;
    tab.title = hostOf(resolved.url) || 'Search';
    tab.secure = /^https:/.test(resolved.url);
    tab.allow_ai = resolved.allowAi;
    tab._hist = tab._hist.slice(0, tab._i + 1);
    tab._hist.push({ url: tab.url, title: tab.title });
    tab._i = tab._hist.length - 1;
    tab.can_back = tab._i > 0;
    tab.can_forward = false;
    mock.panel = null;
    mockHistory.unshift({ url: resolved.url, title: tab.title, time: Date.now() });
    mock.shield.site = hostOf(resolved.url);
    mock.shield.site_blocked = resolved.allowAi ? 0 : 7;
    mockEmit();
  }

  async function mockCall(name, args) {
    await new Promise(function (r) { setTimeout(r, 30); });
    switch (name) {
      case 'bootstrap': return mock;
      case 'navigate': mockNavigate(args.input); return { ok: true };
      case 'new_tab':
        mock.tabs.push(mockTab(mock.tabs.length ? Math.max.apply(null, mock.tabs.map(function (t) { return t.id; })) + 1 : 1, 'New tab', ''));
        mock.active = mock.tabs.length - 1;
        mock.panel = null;
        mockEmit();
        return { ok: true };
      case 'close_tab': {
        var pos = mock.tabs.map(function (t) { return t.id; }).indexOf(Number(args.id));
        if (pos >= 0) mock.tabs.splice(pos, 1);
        if (!mock.tabs.length) mock.tabs.push(mockTab(99, 'New tab', ''));
        mock.active = Math.max(0, Math.min(mock.active, mock.tabs.length - 1));
        mockEmit();
        return { ok: true };
      }
      case 'switch_tab': {
        var idx = mock.tabs.map(function (t) { return t.id; }).indexOf(Number(args.id));
        if (idx >= 0) mock.active = idx;
        mockEmit();
        return { ok: true };
      }
      case 'reorder_tabs': {
        var ids = args.ids || [];
        var ordered = [];
        ids.forEach(function (id) {
          var found = mock.tabs.filter(function (t) { return t.id === id; })[0];
          if (found) ordered.push(found);
        });
        mock.tabs.forEach(function (t) { if (ordered.indexOf(t) < 0) ordered.push(t); });
        mock.tabs = ordered;
        mock.active = Math.max(0, mock.tabs.map(function (t) { return t.id; }).indexOf((mock.tabs[mock.active] || {}).id));
        mockEmit();
        return { ok: true };
      }
      case 'back': case 'forward': {
        var t = mock.tabs[mock.active];
        var next = t._i + (name === 'back' ? -1 : 1);
        if (next >= 0 && next < t._hist.length) {
          t._i = next;
          t.url = t._hist[next].url;
          t.input = t.url;
          t.title = t._hist[next].title;
          t.can_back = t._i > 0;
          t.can_forward = t._i < t._hist.length - 1;
        }
        mockEmit();
        return { ok: true };
      }
      case 'reload': case 'stop': return { ok: true };
      case 'window_state': return { maximized: !!(mock.window && mock.window.maximized) };
      case 'window_minimize': return { ok: true };
      case 'window_toggle_maximize':
        mock.window.maximized = !mock.window.maximized;
        syncWindowControls(mock.window.maximized);
        return { ok: true, maximized: mock.window.maximized };
      case 'window_close': toast('Closing works in the desktop build.'); return { ok: true };
      case 'set_panel':
        mock.panel = mock.panel === args.panel ? null : args.panel;
        mockEmit();
        return { ok: true };
      case 'close_panel':
        mock.panel = null;
        mockEmit();
        return { ok: true };
      case 'set_mode':
        mock.settings.mode = args.mode;
        mockEmit();
        return { ok: true };
      case 'set_setting': {
        if (args.key === 'reset') {
          mock.settings = JSON.parse(JSON.stringify(MOCK_SETTINGS));
          mockEmit();
          return { ok: true };
        }
        mock.settings[args.key] = args.value;
        if (args.key === 'mode') mock.settings.mode = args.value;
        mockEmit();
        return { ok: true, settings: mock.settings };
      }
      case 'toggle_bookmarks_bar':
        mock.settings.bookmarks_bar = !mock.settings.bookmarks_bar;
        mockEmit();
        return { ok: true, visible: mock.settings.bookmarks_bar };
      case 'history_list': {
        var q = String(args.query || '').toLowerCase();
        return { entries: mockHistory.filter(function (e) { return !q || e.title.toLowerCase().indexOf(q) >= 0 || e.url.toLowerCase().indexOf(q) >= 0; }) };
      }
      case 'history_clear': mockHistory = []; mockEmit(); return { ok: true };
      case 'history_remove': mockHistory = mockHistory.filter(function (e) { return e.url !== args.url; }); mockEmit(); return { ok: true };
      case 'bookmarks_list': return { bookmarks: mock.bookmarks };
      case 'bookmark_current': {
        var tab2 = mock.tabs[mock.active];
        if (!tab2 || !tab2.url) { toast('Open a page first.'); return { ok: true }; }
        var existing = mock.bookmarks.filter(function (b) { return b.url === tab2.url; })[0];
        if (existing) mock.bookmarks = mock.bookmarks.filter(function (b) { return b.url !== tab2.url; });
        else mock.bookmarks.unshift({ url: tab2.url, title: tab2.title, added: Date.now() });
        toast(existing ? 'Bookmark removed.' : 'Bookmarked this page.');
        mockEmit();
        return { ok: true };
      }
      case 'bookmark_remove': mock.bookmarks = mock.bookmarks.filter(function (b) { return b.url !== args.url; }); mockEmit(); return { ok: true };
      case 'bookmark_add': mock.bookmarks.unshift({ url: args.url, title: args.title, added: Date.now() }); mockEmit(); return { ok: true };
      case 'shields_stats':
        return {
          stats: { blocked: mock.shield.blocked, requests: mock.shield.requests, bytes: 0, by_site: {}, by_host: {} },
          lists: mock.shield.lists,
          allowlist: mock.shield.allowlist || [],
          site: mock.shield.site,
          site_blocked: mock.shield.site_blocked,
          enabled: mock.shield.enabled,
          allowed: mock.shield.allowed
        };
      case 'shields_toggle':
        mock.settings.shields_enabled = !!args.enabled;
        mock.shield.enabled = !!args.enabled;
        mockEmit();
        return { ok: true, enabled: args.enabled };
      case 'shields_site_toggle':
        mock.shield.allowed = !!args.allowed;
        mockEmit();
        return { ok: true };
      case 'shields_set_list':
        mock.shield.lists = mock.shield.lists.map(function (l) { return l.id === args.id ? Object.assign({}, l, { enabled: !!args.enabled }) : l; });
        return { ok: true, lists: mock.shield.lists };
      case 'shields_rebuild': return { ok: true, lists: mock.shield.lists };
      case 'shields_import': toast('Importing a list opens a file picker in the desktop build.'); return { cancelled: true };
      case 'shields_add_rule': return { ok: true };
      case 'shields_pick': toast('The element picker works on a live page in the desktop build.'); return { ok: true };
      case 'shields_allow_remove': return { ok: true };
      case 'vault_status': return { vault: mock.vault };
      case 'vault_create':
        mock.vault = { exists: true, unlocked: true, count: 0, autolock_minutes: 5, last_activity_ms: 0 };
        mockEmit();
        return { ok: true, vault: mock.vault };
      case 'vault_unlock':
        if (!args.password) throw new Error('Enter the master password.');
        mock.vault.unlocked = true;
        mockEmit();
        return { ok: true, vault: mock.vault };
      case 'vault_lock':
        mock.vault.unlocked = false;
        mockEmit();
        return { ok: true, vault: mock.vault };
      case 'vault_list':
        if (!mock.vault.unlocked) throw new Error('The vault is sealed.');
        return { entries: mockVaultEntries, vault: mock.vault };
      case 'vault_add': {
        var id = 'v' + (mockVaultEntries.length + 1);
        mockVaultEntries.push({ id: id, title: args.title, username: args.username, url: args.url, notes: args.notes, created: Date.now() });
        mock.vault.count = mockVaultEntries.length;
        mockEmit();
        return { ok: true, id: id };
      }
      case 'vault_update': {
        mockVaultEntries = mockVaultEntries.map(function (e) {
          return e.id === args.id ? Object.assign({}, e, { title: args.title, username: args.username, url: args.url, notes: args.notes }) : e;
        });
        return { ok: true };
      }
      case 'vault_delete':
        mockVaultEntries = mockVaultEntries.filter(function (e) { return e.id !== args.id; });
        mock.vault.count = mockVaultEntries.length;
        mockEmit();
        return { ok: true };
      case 'vault_reveal': return { password: 'correct-horse-battery-staple' };
      case 'vault_copy':
        try { await navigator.clipboard.writeText('correct-horse-battery-staple'); } catch (e) {}
        toast('Password copied. Poetry clears it from the clipboard after 25 seconds.');
        return { ok: true };
      case 'vault_generate': {
        var len = Number(args.len) || 20;
        var alphabet = 'abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789' + (args.symbols === false ? '' : '!@#$%^&*+-_=?.');
        var out = '';
        var bytes = new Uint8Array(len);
        if (window.crypto && window.crypto.getRandomValues) window.crypto.getRandomValues(bytes);
        for (var i = 0; i < len; i++) out += alphabet[bytes[i] % alphabet.length];
        return { password: out };
      }
      case 'vault_export': toast('Exports open a save dialog in the desktop build.'); return { cancelled: true };
      case 'extensions_list': return { extensions: mock.extensions };
      case 'extensions_toggle':
        mock.extensions = mock.extensions.map(function (x) { return x.id === args.id ? Object.assign({}, x, { enabled: !!args.enabled }) : x; });
        mockEmit();
        return { ok: true };
      case 'extensions_install': toast('Installing opens a folder picker in the desktop build.'); return { cancelled: true };
      case 'extensions_remove':
        mock.extensions = mock.extensions.filter(function (x) { return x.id !== args.id; });
        mockEmit();
        return { ok: true };
      case 'extensions_reload': return { ok: true };
      case 'extensions_panel': return { name: 'Poetry Clean', html: '<h3 style="margin:0 0 8px;font:400 24px/1.2 Georgia,serif">Poetry Clean</h3><p style="color:var(--muted);font-size:11px;line-height:1.6;margin:0">This local panel is rendered from the extension folder. In the desktop build it can show live counts from the content script.</p><div class="row" style="margin-top:12px"><div class="row-copy"><strong>Cosmetic rules</strong><small>12 selectors active on this site</small></div><span class="site-pill">on</span></div>' };
      case 'choose_wallpaper': toast('The file picker opens in the desktop build.'); return { cancelled: true };
      case 'clear_wallpaper':
        mock.settings.wallpaper = { kind: 'aurora', path: null, fit: 'cover', dim: 0.28, blur: 0, paused: false };
        mockEmit();
        return { ok: true };
      case 'app_info': return { version: APP_VERSION, profile: mock.profile, bridge: 51234, proxy: 51235, extensions: mock.extensions.length, filters: 3, mode: mock.settings.mode };
      case 'open_profile': toast('Opening the profile folder works in the desktop build.'); return { ok: true };
      case 'focus_omnibox': focusOmnibox(); return { ok: true };
      case 'zoom_in': case 'zoom_out': case 'zoom_reset': return { ok: true };
      case 'quit': toast('The browser preview cannot quit the desktop app.'); return { ok: true };
      default: return { ok: true };
    }
  }

  /* ---------- Mock article ---------- */

  function mockPageHTML() {
    var tab = activeTab();
    var title = (tab && tab.title) || 'A quieter way to read the internet';
    return '<article class="mock-article">' +
      '<div class="mock-kicker">Poetry Notes · Essay</div>' +
      '<h1>A quieter way to read<br>the internet</h1>' +
      '<div class="mock-byline">Words by the Poetry team <span></span> 6 min read <span></span> ' + esc(hostOf((tab && tab.url) || 'poetry.example')) + '</div>' +
      '<div class="mock-hero"><div class="mock-hero-glow"></div><span>Poet<em>ry</em></span></div>' +
      '<p class="mock-lead">The web was supposed to feel like a library at dusk: warm light, deep shelves, room to think. Somewhere along the way it became a shopping mall with the lights left on. Poetry is a small attempt to turn them down again.</p>' +
      '<p>This is a mock article rendered by the preview build. In the desktop app, this space is a live page webview — WebView2 on Windows, WebKitGTK on Linux — with the chrome floating above it and Poetry’s filter proxy sitting underneath.</p>' +
      '<h2>What the chrome keeps</h2>' +
      '<p>A tab strip that hides nothing important. An address bar that knows when you are typing a question and when you are typing a place. A shield count that only moves when something was actually stopped. And a vault that stays sealed until you ask.</p>' +
      '<blockquote>“The mind is its own place, and in itself can make a Heaven of Hell, a Hell of Heaven.”<cite>John Milton, Paradise Lost</cite></blockquote>' +
      '<h2>Three speeds, one browser</h2>' +
      '<p>Lightweight suspends the pages you are not reading. Normal keeps the wallpaper moving and the tabs warm. Speed keeps every page hot and gives the active tab the machine. None of them change what the web looks like — only how much of your computer Poetry borrows.</p>' +
      '<div class="mock-cards">' +
        '<div class="mock-card"><strong>Shields, before the request</strong><span>EasyList, EasyPrivacy and Poetry Base are evaluated locally. HTTPS is filtered at the host level; Poetry never decrypts TLS.</span></div>' +
        '<div class="mock-card"><strong>A vault you own</strong><span>Argon2id derives the key. XChaCha20-Poly1305 seals the file. The master password never leaves the process.</span></div>' +
        '<div class="mock-card"><strong>Violet by default</strong><span>48 palettes, every one built around #540569. Paper and Contrast are a click away. Your colours are stored in the profile.</span></div>' +
      '</div>' +
      '<h2>The small print</h2>' +
      '<p>This preview is static. The command sheet, history, shields, vault and settings are fully interactive so you can feel the chrome before the desktop build replaces this article with a real page.</p>' +
      '<div class="mock-end"><i></i> Poetry ' + esc(APP_VERSION) + ' · preview content</div>' +
      '</article>';
  }

  /* ---------- Wiring ---------- */

  function wireEvents() {
    $('#back').addEventListener('click', function () { act('back'); });
    $('#forward').addEventListener('click', function () { act('forward'); });
    $('#reload').addEventListener('click', function () {
      var tab = activeTab();
      act(tab && tab.loading ? 'stop' : 'reload');
    });
    $('#new-tab').addEventListener('click', function () { act('new_tab'); });
    $('#brand-home').addEventListener('click', function () { act('new_tab'); });
    $('#bookmark-star').addEventListener('click', function () { act('bookmark_current'); });
    $('#menu-button').addEventListener('click', function () { openPanel('menu'); });
    $('#win-min').addEventListener('click', function () { act('window_minimize'); });
    $('#win-max').addEventListener('click', function () { act('window_toggle_maximize'); });
    $('#win-close').addEventListener('click', function () { act('window_close'); });
    $('#mode-button').addEventListener('click', function () { openPanel('modes'); });
    $('#shield-button').addEventListener('click', function () { openPanel('shields'); });
    $('#vault-button').addEventListener('click', function () { openPanel('vault'); });

    var urlInput = $('#url-input');
    urlInput.addEventListener('focus', function () { try { urlInput.select(); } catch (e) {} });

    $('#omnibox-form').addEventListener('submit', function (event) {
      event.preventDefault();
      urlInput.blur();
      navigate(urlInput.value);
    });

    $('#tabs').addEventListener('dragstart', onDragStart);
    $('#tabs').addEventListener('dragend', onDragEnd);
    $('#tabs').addEventListener('dragover', onDragOver);
    $('#tabs').addEventListener('drop', onDrop);
    $('#tabs').addEventListener('auxclick', onMouseAux);

    var navFrame = 0;
    $('#surface').addEventListener('scroll', function () {
      if (navFrame) return;
      navFrame = requestAnimationFrame(function () { navFrame = 0; syncSettingsNav(); });
    }, { passive: true });

    document.addEventListener('click', function (event) { void onClick(event); });
    document.addEventListener('submit', onSubmit);
    document.addEventListener('input', onInput);
    document.addEventListener('change', onChange);
    document.addEventListener('keydown', onKeyDown);

    $('#modal-root').addEventListener('click', function (event) {
      if (event.target === $('#modal-root')) closeModal();
    });

    if (LIVE && TAURI.event && typeof TAURI.event.listen === 'function') {
      TAURI.event.listen('poetry-state', function (event) {
        if (!uiEventSeen) { uiEventSeen = true; quiet('ui_event'); }
        applyState(event.payload);
      });
      TAURI.event.listen('poetry-toast', function (event) { if (event.payload) toast(event.payload.text, event.payload.kind); });
      TAURI.event.listen('poetry-command', function (event) {
        if (event.payload && event.payload.command === 'focus-omnibox') focusOmnibox();
      });
      TAURI.event.listen('poetry-window-focus', function (event) {
        windowFocused = !!(event.payload && event.payload.focused);
        updateWallpaperPlayback();
      });
      TAURI.event.listen('poetry-window-state', function (event) {
        if (event.payload) syncWindowControls(!!event.payload.maximized);
      });
    }
  }

  function startVaultWatch() {
    setInterval(async function () {
      if (!LIVE || !S || !S.vault || !S.vault.unlocked) return;
      var status = await quiet('vault_status');
      if (!status || !status.vault || !S || !S.vault) return;
      var wasUnlocked = S.vault.unlocked;
      S.vault = status.vault;
      if (wasUnlocked && !S.vault.unlocked) {
        var dot = $('#vault-dot');
        if (dot) dot.hidden = true;
        if (S.panel === 'vault') renderVault();
        else toast('Vault locked after inactivity.');
      }
    }, 30000);
  }

  async function boot() {
    wireEvents();
    try {
      if (!LIVE) prepareMock();
      if (LIVE) {
        S = await call('bootstrap');
        appInfo = await quiet('app_info');
      } else {
        S = mock;
        appInfo = await mockCall('app_info', {});
      }
      applyState(S);
      var winState = await quiet('window_state');
      if (winState) syncWindowControls(!!winState.maximized);
    } catch (err) {
      console.error(err);
      document.body.classList.add('booted');
      $('#surface').innerHTML = '<div class="panel"><div class="card card-pad" style="margin-top:40px"><h1 class="panel-title">Poetry could not start</h1><p class="panel-sub">' + esc(errorText(err)) + '</p><p class="form-note">Check the profile log, then start Poetry again.</p></div></div>';
      toast('The Poetry core did not answer: ' + errorText(err), 'error');
    }
    document.body.classList.remove('booting');
    document.body.classList.add('booted');
    window.__POETRY_UI_READY__ = true;
    startClock();
    startVaultWatch();
    if (LIVE) quiet('ui_ready', {
      tabs: (S && S.tabs ? S.tabs.length : 0),
      controls: $$('.window-button').length,
      drag: $$('[data-tauri-drag-region]').length
    });
  }

  boot();
})();
