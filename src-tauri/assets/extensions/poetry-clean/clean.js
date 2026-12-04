// Poetry Clean — small, readable, no remote code.
(function () {
  var selectors = [
    '[class*="cookie-wall"]',
    '[id*="cookie-wall"]',
    '[class*="cookie-banner"]',
    '[id*="cookie-banner"]',
    '[class*="consent-banner"]',
    '[class*="newsletter-popup"]',
    '[class*="newsletter-modal"]',
    '[data-testid="cookie-banner"]'
  ];
  var seen = new WeakSet();
  function sweep() {
    selectors.forEach(function (selector) {
      document.querySelectorAll(selector).forEach(function (node) {
        if (seen.has(node)) return;
        seen.add(node);
        var text = (node.innerText || "").toLowerCase();
        // Never remove a whole article that merely contains the word "cookie".
        if (node.querySelector("article, main, [role=main]")) return;
        if (text.length > 900 && text.indexOf("privacy") === -1) return;
        node.style.setProperty("display", "none", "important");
      });
    });
    if (document.body) {
      document.body.classList.add("poetry-clean-scroll");
    }
  }
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", sweep, { once: true });
  } else {
    sweep();
  }
  var scheduled = false;
  var observer = new MutationObserver(function () {
    if (scheduled) return;
    scheduled = true;
    setTimeout(function () {
      scheduled = false;
      sweep();
    }, 350);
  });
  observer.observe(document.documentElement, { childList: true, subtree: true });
})();
