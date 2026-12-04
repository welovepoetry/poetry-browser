/* Poetry page bridge. Injected at document start. */
(function () {
  "use strict";
  var config = __POETRY_CONFIG__;
  if (window.top !== window || window.__poetryBridgeLoaded) return;
  window.__poetryBridgeLoaded = true;

  var nativeInvoke = null;
  try {
    if (window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === "function") {
      nativeInvoke = window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
    }
  } catch (e) {}

  function httpPost(kind, payload) {
    var endpoint = config.endpoint + (kind === "classes" ? "/classes" : "/event");
    var body = JSON.stringify({
      tab_id: config.tab_id,
      token: config.token,
      kind: kind,
      payload: payload || {}
    });
    try {
      return fetch(endpoint, {
        method: "POST",
        headers: { "Content-Type": "text/plain" },
        body: body,
        keepalive: true
      }).then(function (r) { return r.json(); }).catch(function () { return null; });
    } catch (e) {
      return Promise.resolve(null);
    }
  }

  function post(kind, payload) {
    if (nativeInvoke) {
      try {
        var p = nativeInvoke("page_event", {
          tabId: config.tab_id,
          token: config.token,
          kind: kind,
          payload: payload || {}
        });
        if (p && typeof p.then === "function") {
          return p.catch(function () { return httpPost(kind, payload); });
        }
      } catch (e) {}
    }
    return httpPost(kind, payload);
  }

  function report(kind, payload) {
    try { post(kind, payload); } catch (e) {}
  }

  function addStyle(id, css) {
    var el = document.getElementById(id);
    var root = document.head || document.documentElement;
    if (!root) {
      document.addEventListener("DOMContentLoaded", function () { addStyle(id, css); }, { once: true });
      return null;
    }
    if (!el) {
      el = document.createElement("style");
      el.id = id;
      el.setAttribute("data-poetry", "style");
      root.appendChild(el);
    }
    el.textContent = css || "";
    return el;
  }

  function removeStyle(id) {
    var el = document.getElementById(id);
    if (el) el.remove();
  }

  var lastUrl = location.href;
  var lastTitle = null;
  var lastFavicon = null;
  var lastLogin = null;
  var lastAiClick = 0;
  var genericRuns = 0;
  var genericCss = "";
  var extensionCss = "";
  var pickerCleanup = null;
  var mode = "normal";
  var currentCosmetic = config.cosmetic || "";
  var currentPickerCss = "";
  var speedPrefetchHandler = null;
  var lightweightVideos = [];
  var lightweightImages = [];
  var lightweightFrames = [];

  function reportUrl() {
    if (location.href !== lastUrl) {
      lastUrl = location.href;
      report("url", { url: lastUrl });
      applyAI();
      reportFavicon();
    }
  }

  function reportTitle() {
    var title = "";
    try { title = document.title || ""; } catch (e) { return; }
    if (title !== lastTitle) {
      lastTitle = title;
      report("title", { title: title });
    }
  }

  function reportFavicon() {
    var nodes = document.querySelectorAll("link[rel~='icon'], link[rel='shortcut icon'], link[rel='apple-touch-icon']");
    var href = "";
    for (var i = 0; i < nodes.length; i++) {
      if (nodes[i].href) { href = nodes[i].href; break; }
    }
    if (href && href !== lastFavicon) {
      lastFavicon = href;
      report("favicon", { url: href });
    }
  }

  function reportLogin() {
    var has = false;
    try {
      has = !!document.querySelector("input[type='password'], input[autocomplete='current-password']");
    } catch (e) {}
    if (has !== lastLogin) {
      lastLogin = has;
      report("login", { has: has });
    }
  }

  function matchesAny(regexes) {
    if (!regexes || !regexes.length) return false;
    for (var i = 0; i < regexes.length; i++) {
      try {
        if (new RegExp(regexes[i]).test(location.href)) return true;
      } catch (e) {}
    }
    return false;
  }

  function runExtensions(at) {
    if (!config.extensions) return;
    config.extensions.forEach(function (ext) {
      if (!matchesAny(ext.regexes)) return;
      if (ext.css) {
        extensionCss += "\n/* " + ext.name + " */\n" + ext.css;
      }
      var runAt = ext.run_at || "document_end";
      if (runAt !== at) return;
      if (!ext.js) return;
      try {
        // Extension code is local, installed by the user. A syntax error is
        // contained to that extension instead of taking down the page bridge.
        new Function("poetry", ext.js)({ id: ext.id, name: ext.name });
      } catch (e) {
        try { console.warn("[Poetry] extension " + ext.name + " failed", e); } catch (_) {}
      }
    });
    if (extensionCss) addStyle("poetry-extension-css", extensionCss);
  }

  function applyMode(next) {
    var previous = mode;
    mode = next || "normal";
    var css = "";
    if (mode !== "speed") stopSpeedPrefetch();
    if (mode === "lightweight") {
      css = "*,*::before,*::after{animation-duration:0.001ms !important;animation-iteration-count:1 !important;transition-duration:0.001ms !important;scroll-behavior:auto !important}";
      if (previous !== "lightweight") applyLightweight();
    } else if (mode === "speed") {
      if (previous === "lightweight") restoreLightweight();
      css = "html{scroll-behavior:auto}";
      if (!speedPrefetchHandler) {
        var prefetched = 0;
        speedPrefetchHandler = function (event) {
          if (prefetched >= 24) return;
          var a = event.target && event.target.closest ? event.target.closest("a[href]") : null;
          if (!a || a.hasAttribute("download")) return;
          var rel = (a.getAttribute("rel") || "").toLowerCase();
          if (rel.indexOf("nofollow") >= 0 || rel.indexOf("external") >= 0) return;
          var url;
          try { url = new URL(a.href, location.href); } catch (e) { return; }
          if (url.origin !== location.origin) return;
          // GET requests can have side effects (sign-out, delete). Only warm
          // plain document paths, never query strings or destructive routes.
          if (url.search) return;
          if (/(log-?out|sign-?out|delete|remove|unsubscribe)/i.test(url.pathname)) return;
          if (document.querySelector("link[data-poetry-prefetch='" + url.pathname.replace(/'/g, "%27") + "']")) return;
          var link = document.createElement("link");
          link.rel = "prefetch";
          link.as = "document";
          link.href = url.href;
          link.setAttribute("data-poetry-prefetch", url.pathname);
          document.head.appendChild(link);
          prefetched++;
        };
        document.addEventListener("mouseover", speedPrefetchHandler, true);
      }
    } else if (previous === "lightweight") {
      restoreLightweight();
    }
    addStyle("poetry-mode", css);
  }

  function applyLightweight() {
    try {
      document.querySelectorAll("video").forEach(function (v) {
        if (v.__poetryLight) return;
        v.__poetryLight = true;
        lightweightVideos.push({
          el: v,
          playing: !v.paused && !v.ended,
          autoplay: v.hasAttribute("autoplay"),
          preload: v.getAttribute("preload")
        });
        if (v.autoplay || !v.paused) {
          try { v.pause(); } catch (e) {}
        }
        v.removeAttribute("autoplay");
        try { v.preload = "none"; } catch (e) {}
      });
      document.querySelectorAll("img").forEach(function (img) {
        if (img.__poetryLight) return;
        img.__poetryLight = true;
        lightweightImages.push({
          el: img,
          loading: img.getAttribute("loading"),
          decoding: img.getAttribute("decoding")
        });
        if (img.getAttribute("loading") !== "lazy") img.setAttribute("loading", "lazy");
        img.setAttribute("decoding", "async");
      });
      document.querySelectorAll("iframe").forEach(function (frame) {
        if (frame.__poetryLight) return;
        frame.__poetryLight = true;
        lightweightFrames.push({ el: frame, loading: frame.getAttribute("loading") });
        frame.setAttribute("loading", "lazy");
      });
    } catch (e) {}
  }

  function restoreLightweight() {
    lightweightVideos.forEach(function (item) {
      var v = item.el;
      if (!v || !v.isConnected) return;
      try {
        delete v.__poetryLight;
        if (item.autoplay) v.setAttribute("autoplay", "");
        if (item.preload === null) v.removeAttribute("preload");
        else v.setAttribute("preload", item.preload);
        if (item.playing) {
          var play = v.play();
          if (play && play.catch) play.catch(function () {});
        }
      } catch (e) {}
    });
    lightweightVideos = [];
    lightweightImages.forEach(function (item) {
      var img = item.el;
      if (!img || !img.isConnected) return;
      delete img.__poetryLight;
      if (item.loading === null) img.removeAttribute("loading");
      else img.setAttribute("loading", item.loading);
      if (item.decoding === null) img.removeAttribute("decoding");
      else img.setAttribute("decoding", item.decoding);
    });
    lightweightImages = [];
    lightweightFrames.forEach(function (item) {
      var frame = item.el;
      if (!frame || !frame.isConnected) return;
      delete frame.__poetryLight;
      if (item.loading === null) frame.removeAttribute("loading");
      else frame.setAttribute("loading", item.loading);
    });
    lightweightFrames = [];
  }

  // Called by the Rust chrome when the performance mode changes on a live page.
  window.poetrySetMode = function (next) {
    applyMode(next);
  };

  window.poetrySetAI = function (hidden) {
    config.ai_hidden = !!hidden;
    applyAI();
  };

  window.poetrySetCosmetic = function (css) {
    currentCosmetic = typeof css === "string" ? css : "";
    applyCosmetics();
  };

  function stopSpeedPrefetch() {
    if (!speedPrefetchHandler) return;
    document.removeEventListener("mouseover", speedPrefetchHandler, true);
    speedPrefetchHandler = null;
    try {
      document.querySelectorAll("link[data-poetry-prefetch]").forEach(function (link) {
        link.parentNode.removeChild(link);
      });
    } catch (e) {}
  }

  var AI_HIDE_CSS = [
    "#summarizer",
    "[data-testid='summarizer']",
    "[data-type='summarizer']",
    ".summarizer",
    "[class*='summarizer']",
    "[data-testid='ai-summary']",
    "[class*='ai-summary']",
    "#ai-summary",
    ".answer-with-ai",
    "[class*='answer-with-ai']",
    "[class*='ai-answer']"
  ].join(",") + "{display:none !important}";

  function isBraveSearch() {
    return location.hostname === "search.brave.com" || location.hostname.endsWith(".search.brave.com");
  }

  function aiRequested() {
    try {
      var params = new URLSearchParams(location.search);
      return params.get("poetry_ai") === "1" || location.hash.indexOf("poetry_ai=1") !== -1;
    } catch (e) {
      return false;
    }
  }

  function clickBraveAi() {
    var now = Date.now();
    if (now - lastAiClick < 1500) return;
    lastAiClick = now;
    var nodes;
    try {
      nodes = document.querySelectorAll("button, a, [role='button']");
    } catch (e) {
      return;
    }
    for (var i = 0; i < nodes.length; i++) {
      var text = (nodes[i].textContent || "").trim().toLowerCase();
      if (!text || text.length > 70) continue;
      if (/answer with ai|ai summary|summarize|summarise|get ai summary/.test(text)) {
        try { nodes[i].click(); } catch (e) {}
        return;
      }
    }
  }

  function applyAI() {
    if (!isBraveSearch()) return;
    var show = !config.ai_hidden || aiRequested();
    if (!show) {
      addStyle("poetry-ai-hide", AI_HIDE_CSS);
      return;
    }
    removeStyle("poetry-ai-hide");
    if (aiRequested()) {
      setTimeout(clickBraveAi, 600);
      setTimeout(clickBraveAi, 2200);
    }
  }

  function collectGenericSelectors() {
    if (genericRuns >= 8) return;
    genericRuns++;
    var classes = [];
    var ids = [];
    var classSeen = new Set();
    var idSeen = new Set();
    var nodes;
    try {
      nodes = document.querySelectorAll("[class], [id]");
    } catch (e) {
      return;
    }
    var limit = Math.min(nodes.length, 5000);
    for (var i = 0; i < limit; i++) {
      var el = nodes[i];
      if (el.closest && el.closest("[data-poetry]")) continue;
      var id = el.id;
      if (id && !idSeen.has(id) && ids.length < 900) {
        idSeen.add(id);
        ids.push(id);
      }
      var list = el.classList;
      if (list) {
        for (var j = 0; j < list.length && classes.length < 1600; j++) {
          var c = list[j];
          if (!classSeen.has(c)) {
            classSeen.add(c);
            classes.push(c);
          }
        }
      }
    }
    post("classes", { url: location.href, classes: classes, ids: ids }).then(function (result) {
      if (result && result.css) {
        genericCss = result.css;
        applyCosmetics();
      }
    }).catch(function () {});
  }

  function applyCosmetics() {
    var css = currentCosmetic + "\n" + currentPickerCss + "\n" + genericCss;
    addStyle("poetry-cosmetics", css);
  }

  function cssEscape(value) {
    if (window.CSS && window.CSS.escape) return window.CSS.escape(value);
    return String(value).replace(/([^a-zA-Z0-9_-])/g, "\\$1");
  }

  function selectorFor(el) {
    if (!el || el.nodeType !== 1) return "";
    if (el.id && /^[A-Za-z][\w-]*$/.test(el.id)) return "#" + cssEscape(el.id);
    var parts = [];
    var node = el;
    while (node && node.nodeType === 1 && parts.length < 5) {
      var part = node.tagName.toLowerCase();
      if (node.classList && node.classList.length) {
        var picked = [];
        for (var i = 0; i < node.classList.length && picked.length < 2; i++) {
          var c = node.classList[i];
          if (/^[A-Za-z][\w-]*$/.test(c)) picked.push("." + cssEscape(c));
        }
        part += picked.join("");
      }
      var parent = node.parentElement;
      if (parent) {
        var same = [];
        for (var k = 0; k < parent.children.length; k++) {
          if (parent.children[k].tagName === node.tagName) same.push(parent.children[k]);
        }
        if (same.length > 1) part += ":nth-of-type(" + (same.indexOf(node) + 1) + ")";
      }
      parts.unshift(part);
      if (node.id) break;
      node = parent;
    }
    return parts.join(" > ");
  }

  window.poetryHideSelector = function (selector) {
    if (!selector) return;
    currentPickerCss += "\n" + selector + "{display:none !important}";
    applyCosmetics();
  };

  window.poetryStartPicker = function () {
    if (pickerCleanup) return;
    var highlighted = null;
    var previousOutline = "";
    var previousOffset = "";
    var hint = document.createElement("div");
    hint.id = "poetry-picker-hint";
    hint.setAttribute("data-poetry", "picker");
    hint.textContent = "Click an element to hide it  ·  Esc to cancel";
    hint.style.cssText = "position:fixed;left:50%;bottom:26px;transform:translateX(-50%);z-index:2147483647;padding:10px 16px;border-radius:999px;background:rgba(20,8,30,.94);color:#f6eaff;font:600 13px/1 system-ui,sans-serif;border:1px solid rgba(192,132,252,.55);box-shadow:0 12px 40px rgba(0,0,0,.45);pointer-events:none;letter-spacing:.01em";
    (document.body || document.documentElement).appendChild(hint);

    function restore() {
      if (highlighted) {
        highlighted.style.outline = previousOutline;
        highlighted.style.outlineOffset = previousOffset;
      }
    }
    function onMove(event) {
      var el = document.elementFromPoint(event.clientX, event.clientY);
      if (!el || el === highlighted || el.id === "poetry-picker-hint") return;
      restore();
      highlighted = el;
      previousOutline = el.style.outline;
      previousOffset = el.style.outlineOffset;
      el.style.outline = "2px solid #d8b4fe";
      el.style.outlineOffset = "-2px";
    }
    function cleanup() {
      restore();
      try { hint.remove(); } catch (e) {}
      document.removeEventListener("mousemove", onMove, true);
      document.removeEventListener("click", onClick, true);
      document.removeEventListener("keydown", onKey, true);
      pickerCleanup = null;
    }
    function onClick(event) {
      event.preventDefault();
      event.stopPropagation();
      var el = document.elementFromPoint(event.clientX, event.clientY) || highlighted;
      var selector = selectorFor(el);
      cleanup();
      if (selector && selector !== "html" && selector !== "body") {
        report("picker", { selector: selector });
      }
    }
    function onKey(event) {
      if (event.key === "Escape") {
        event.preventDefault();
        cleanup();
      }
    }
    pickerCleanup = cleanup;
    document.addEventListener("mousemove", onMove, true);
    document.addEventListener("click", onClick, true);
    document.addEventListener("keydown", onKey, true);
  };

  function onShortcut(event) {
    if (event.isComposing) return;
    var ctrl = event.ctrlKey || event.metaKey;
    var key = (event.key || "").toLowerCase();
    var action = "";
    if (ctrl && !event.shiftKey && key === "l") action = "focus-omnibox";
    else if (ctrl && !event.shiftKey && key === "t") action = "new-tab";
    else if (ctrl && !event.shiftKey && key === "w") action = "close-tab";
    else if (ctrl && key === "r") action = "reload";
    else if (ctrl && !event.shiftKey && key === "d") action = "bookmark";
    else if (ctrl && key === "h") action = "history";
    else if (ctrl && key === ",") action = "settings";
    else if (ctrl && event.shiftKey && key === "b") action = "toggle-bookmarks";
    else if (ctrl && (key === "+" || key === "=")) action = "zoom-in";
    else if (ctrl && key === "-") action = "zoom-out";
    else if (ctrl && key === "0") action = "zoom-reset";
    else if (event.altKey && event.key === "ArrowLeft") action = "back";
    else if (event.altKey && event.key === "ArrowRight") action = "forward";
    else if (event.key === "F5") action = "reload";
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    report("shortcut", { action: action });
  }

  function tick() {
    reportUrl();
    reportTitle();
    reportLogin();
    if (document.readyState !== "loading") reportFavicon();
  }

  function start() {
    runExtensions("document_start");
    applyMode(config.mode || "normal");
    applyAI();
    applyCosmetics();
    if (config.custom_css) addStyle("poetry-custom-css", config.custom_css);
    setTimeout(function () {
      reportUrl();
      reportTitle();
      reportFavicon();
      reportLogin();
      if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", onReady, { once: true });
      } else {
        onReady();
      }
    }, 30);
    setInterval(tick, 1000);
  }

  function onReady() {
    runExtensions("document_end");
    if (mode === "lightweight") applyLightweight();
    else applyMode(mode);
    applyAI();
    applyCosmetics();
    setTimeout(collectGenericSelectors, 900);
    setTimeout(collectGenericSelectors, 2600);
    setTimeout(collectGenericSelectors, 5200);
  }

  try {
    var push = history.pushState;
    var replace = history.replaceState;
    history.pushState = function () {
      var result = push.apply(this, arguments);
      setTimeout(reportUrl, 40);
      return result;
    };
    history.replaceState = function () {
      var result = replace.apply(this, arguments);
      setTimeout(reportUrl, 40);
      return result;
    };
  } catch (e) {}

  document.addEventListener("keydown", onShortcut, true);
  start();
})();
