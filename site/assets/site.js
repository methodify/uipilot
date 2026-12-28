/* uipilot site script. Enhancement only: every page reads and works without it.
   Theme button, copy buttons, and docs search. No dependencies. */
(function () {
  var root = document.documentElement, base = root.dataset.base || "/";

  /* Theme: the system setting decides until the reader chooses. The button names the theme it
     switches to. A one-line script in <head> applies a stored choice before the first paint. */
  var key = "uipilot-theme", themeButton = document.querySelector(".theme");
  function dark() {
    return root.dataset.theme ? root.dataset.theme === "dark" : matchMedia("(prefers-color-scheme:dark)").matches;
  }
  function label() { themeButton.textContent = dark() ? "Light theme" : "Dark theme"; }
  if (themeButton) {
    themeButton.hidden = false;
    label();
    themeButton.addEventListener("click", function () {
      root.dataset.theme = dark() ? "light" : "dark";
      label();
      try { localStorage.setItem(key, root.dataset.theme); } catch (e) {}
    });
  }

  /* Copy: in a shell block, copy the commands only. Leave out the prompt and the output. */
  document.querySelectorAll("[data-copy]").forEach(function (button) {
    if (!navigator.clipboard) return;
    button.hidden = false;
    button.addEventListener("click", function () {
      var pre = button.closest(".code").querySelector("pre"), text = pre.innerText;
      if (pre.dataset.lang === "console") {
        var out = [], more = false;
        text.split("\n").forEach(function (line) {
          if (line.indexOf("$ ") === 0) { out.push(line.slice(2)); more = /\\$/.test(line); }
          else if (more) { out.push(line); more = /\\$/.test(line); }
        });
        if (out.length) text = out.join("\n");
      }
      navigator.clipboard.writeText(text).then(function () {
        button.textContent = "Copied";
        setTimeout(function () { button.textContent = "Copy"; }, 1500);
      });
    });
  });

  /* Search: a JSON index built with the site, fetched on first use. One entry per section. */
  var form = document.querySelector(".search");
  if (!form || !window.fetch) return;
  var input = form.querySelector("input"), box = form.querySelector(".results");
  var index = null, loading = null, failed = false;
  form.hidden = false;

  function load() {
    if (!loading) {
      loading = fetch(base + "search.json")
        .then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); })
        .then(function (entries) {
          entries.forEach(function (e) { e.pl = e.p.toLowerCase(); e.hl = e.h.toLowerCase(); e.tl = e.t.toLowerCase(); });
          index = entries;
        })
        .catch(function () { index = []; failed = true; });
    }
    return loading;
  }
  function esc(s) {
    return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  }
  function mark(text, terms) {
    var re = new RegExp(terms.map(function (t) { return t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"); }).join("|"), "gi");
    var out = "", last = 0, m;
    while ((m = re.exec(text))) {
      if (!m[0]) { re.lastIndex++; continue; }
      out += esc(text.slice(last, m.index)) + "<mark>" + esc(m[0]) + "</mark>";
      last = m.index + m[0].length;
    }
    return out + esc(text.slice(last));
  }
  function find(terms) {
    var hits = [];
    index.forEach(function (e) {
      var score = 0;
      for (var i = 0; i < terms.length; i++) {
        var t = terms[i], s = 0;
        if (e.hl.indexOf(t) >= 0) s += e.hl.indexOf(t) === 0 ? 12 : 8;
        if (e.pl.indexOf(t) >= 0) s += e.h ? 4 : 10;
        if (e.tl.indexOf(t) >= 0) s += 1;
        if (!s) return;
        score += s;
      }
      hits.push({ e: e, score: score });
    });
    hits.sort(function (a, b) { return b.score - a.score; });
    return hits.slice(0, 10);
  }
  function snippet(e, terms) {
    var at = -1;
    terms.forEach(function (t) { var i = e.tl.indexOf(t); if (i >= 0 && (at < 0 || i < at)) at = i; });
    var start = Math.max(0, at - 50);
    if (start) { var sp = e.t.indexOf(" ", start); if (sp >= 0 && sp < at) start = sp + 1; }
    var cut = e.t.slice(start, start + 150);
    return (start ? "\u2026" : "") + mark(cut, terms) + (start + 150 < e.t.length ? "\u2026" : "");
  }
  function close() { box.hidden = true; box.innerHTML = ""; }
  function render() {
    var terms = input.value.toLowerCase().split(/\s+/).filter(Boolean);
    if (!terms.length) { close(); return; }
    var html;
    if (failed) {
      html = "<p role=\"status\">The search index did not load. Reload the page to try again.</p>";
    } else {
      var hits = find(terms);
      html = "<p role=\"status\">" + (hits.length
        ? (hits.length === 1 ? "1 result" : hits.length + " results") + ". Use the arrow keys to move through them."
        : "No page matches. Try a command, type, or feature name.") + "</p>";
      if (hits.length) {
        html += "<ul>" + hits.map(function (hit) {
          var e = hit.e;
          return "<li><a href=\"" + esc(base + e.u) + "\"><span class=\"where\">" + mark(e.h || e.p, terms)
            + (e.h ? " <i>in " + esc(e.p) + "</i>" : "") + "</span><span class=\"snip\">" + snippet(e, terms) + "</span></a></li>";
        }).join("") + "</ul>";
      }
    }
    box.innerHTML = html;
    box.hidden = false;
  }

  input.addEventListener("focus", function () { load(); if (input.value) load().then(render); });
  input.addEventListener("input", function () { load().then(render); });
  form.addEventListener("submit", function (ev) {
    ev.preventDefault();
    var first = box.querySelector("a");
    if (first) location.href = first.href;
  });
  form.addEventListener("keydown", function (ev) {
    if (ev.key === "Escape") { close(); input.focus(); return; }
    if (ev.key !== "ArrowDown" && ev.key !== "ArrowUp") return;
    var stops = [input].concat([].slice.call(box.querySelectorAll("a")));
    var i = stops.indexOf(document.activeElement) + (ev.key === "ArrowDown" ? 1 : -1);
    if (i >= 0 && i < stops.length) { stops[i].focus(); ev.preventDefault(); }
  });
  document.addEventListener("click", function (ev) { if (!form.contains(ev.target)) close(); });
  document.addEventListener("focusin", function (ev) { if (!form.contains(ev.target)) close(); });
  document.addEventListener("keydown", function (ev) {
    var t = ev.target;
    if (ev.key !== "/" || ev.ctrlKey || ev.metaKey || ev.altKey) return;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable) return;
    ev.preventDefault();
    input.focus();
  });
})();
