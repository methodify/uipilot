#!/usr/bin/env node
// Builds the uipilot site into site/dist/.
//
//   node build.mjs [--allow-missing] [--base=/path/] [--site-url=https://host] [--docs=DIR] [--out=DIR]
//
// The markdown in ../docs is the source of truth. This script renders the pages named in
// nav.json with the templates in templates/, following the contract in DESIGN.md ("What the
// build emits"). See README.md for the rest.

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';
import hljs from 'highlight.js/lib/core';
import bash from 'highlight.js/lib/languages/bash';
import ini from 'highlight.js/lib/languages/ini';
import json from 'highlight.js/lib/languages/json';
import rust from 'highlight.js/lib/languages/rust';
import inspector from './inspector.mjs';

const SITE = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(SITE, '..');

// ---------- settings ----------

const flags = new Map();
for (const arg of process.argv.slice(2)) {
  const m = /^--([a-z-]+)(?:=(.*))?$/.exec(arg);
  if (!m) fail([`Unknown argument: ${arg}`]);
  flags.set(m[1], m[2] ?? true);
}
for (const name of flags.keys()) {
  if (!['allow-missing', 'base', 'site-url', 'docs', 'out'].includes(name)) fail([`Unknown option: --${name}`]);
}
const setting = (flag, env, fallback) => {
  const v = flags.get(flag);
  return typeof v === 'string' ? v : process.env[env] || fallback;
};

const ALLOW_MISSING = flags.has('allow-missing');
// BASE is the path the site is served under, with a slash at both ends: "/" or "/uipilot/".
const BASE = `/${setting('base', 'BASE', '/')}/`.replace(/\/{2,}/g, '/');
// SITE_URL is the origin, with no path and no trailing slash. Every absolute URL is SITE_URL + BASE + path.
const SITE_URL = setting('site-url', 'SITE_URL', 'https://ui-pilot.dev').replace(/\/+$/, '');
const DOCS = path.resolve(setting('docs', 'DOCS_DIR', path.join(REPO_ROOT, 'docs')));
const OUT = path.resolve(setting('out', 'OUT_DIR', path.join(SITE, 'dist')));
const REPO_URL = 'https://github.com/methodify/uipilot';
const BRANCH = 'master';
const DOCS_IN_REPO = 'docs';

const SITE_TITLE = 'uipilot: drive egui and GPUI apps by structure, not pixels';
const SITE_DESCRIPTION = 'uipilot lets an AI agent, a script, or a test drive and inspect a native Rust GUI app '
  + 'through semantic commands and structured snapshots, not screenshots or pixel coordinates.';

// ---------- small helpers ----------

const errors = []; // always stop the build
const missing = []; // stop the build unless --allow-missing

function fail(lines) {
  console.error(`\nbuild failed:\n${lines.map((l) => `  - ${l}`).join('\n')}\n`);
  process.exit(1);
}
const read = (file) => fs.readFileSync(file, 'utf8');
function write(rel, content) {
  const file = path.join(OUT, rel);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
}
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const unesc = (s) => s.replace(/&#x([0-9a-f]+);/gi, (m, hex) => String.fromCodePoint(parseInt(hex, 16)))
  .replace(/&#(\d+);/g, (m, dec) => String.fromCodePoint(Number(dec)))
  .replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&');
const plain = (html) => unesc(html.replace(/<[^>]+>/g, '')).replace(/\s+/g, ' ').trim();
const posix = path.posix;

/** Site-root-relative path to URL path under BASE. */
const url = (rel) => BASE + rel;
const absolute = (rel) => SITE_URL + BASE + rel;
/** docs-relative "guide/cli.md" to the site-relative path of its HTML page. */
const pagePath = (file) => (file === 'index.md' ? 'docs/' : `docs/${file.replace(/\.md$/, '.html')}`);
const pageFile = (file) => (file === 'index.md' ? 'docs/index.html' : `docs/${file.replace(/\.md$/, '.html')}`);
const rawPath = (file) => `docs/${file}`;

function fill(template, vars, name) {
  return template.replace(/\{\{([a-z0-9_]+)\}\}/g, (m, key) => {
    if (!(key in vars)) throw new Error(`${name}: unknown template variable ${m}`);
    return vars[key];
  });
}

// ---------- facts read from the workspace, so the home page can't drift from the code ----------

function cargoFacts() {
  const root = read(path.join(REPO_ROOT, 'Cargo.toml'));
  const pick = (text, re, what) => {
    const m = re.exec(text);
    if (!m) fail([`Could not read ${what} from Cargo.toml. Update cargoFacts() in site/build.mjs.`]);
    return m[1];
  };
  const version = pick(root, /\[workspace\.package\][^[]*?\bversion\s*=\s*"([^"]+)"/, 'the workspace version');
  const egui = pick(root, /^egui\s*=\s*"([^"]+)"/m, 'the egui version');
  // The GPUI crate is its own workspace. Its directory is renamed with the project.
  const gpuiToml = ['uipilot_gpui', 'gpui_agent'].map((d) => path.join(REPO_ROOT, d, 'Cargo.toml')).find((f) => fs.existsSync(f));
  if (!gpuiToml) fail(['Could not find the GPUI crate (uipilot_gpui/Cargo.toml). Update cargoFacts() in site/build.mjs.']);
  const gpui = pick(read(gpuiToml), /^gpui\s*=\s*\{[^}]*\bversion\s*=\s*"([^"]+)"/m, 'the gpui version');
  return { version, minor: version.split('.').slice(0, 2).join('.'), egui, gpui };
}

// ---------- code blocks and highlighting ----------

hljs.registerLanguage('bash', bash);
hljs.registerLanguage('ini', ini);
hljs.registerLanguage('json', json);
hljs.registerLanguage('rust', rust);

const SHELL = new Set(['console', 'sh', 'bash', 'shell', 'shellsession', 'zsh']);
const HLJS_LANG = { rust: 'rust', rs: 'rust', toml: 'ini', json: 'json', jsonc: 'json' };
const CAPTION = { rust: 'Rust', rs: 'Rust', toml: 'TOML', json: 'JSON', jsonc: 'JSON', text: '', txt: '', plain: '', '': '' };
// Weight-first highlighting: five classes, and no rule for anything else (DESIGN.md).
const TOKEN_CLASS = {
  'hljs-keyword': 'tok-kw', 'hljs-meta': 'tok-kw', 'hljs-section': 'tok-kw',
  'hljs-string': 'tok-str',
  'hljs-number': 'tok-num', 'hljs-literal': 'tok-num',
  'hljs-comment': 'tok-com',
};

/** Maps highlight.js spans onto the five token classes and drops every other span. */
function mapTokens(html) {
  const open = [];
  return html.replace(/<span class="([^"]*)">|<\/span>/g, (tag, classes) => {
    if (tag === '</span>') return open.pop() ? '</span>' : '';
    const cls = TOKEN_CLASS[classes.split(' ')[0]];
    // A string inside a string, or a keyword inside a comment, adds nothing.
    const keep = cls && !open.some(Boolean);
    open.push(keep);
    return keep ? `<span class="${cls}">` : '';
  });
}
const highlight = (language, source) => mapTokens(hljs.highlight(source, { language, ignoreIllegals: true }).value);

/** A shell block. Lines that start with "$ " are commands; the rest is output and stays plain. */
function highlightShell(source) {
  const lines = source.split('\n');
  if (!lines.some((l) => l.startsWith('$ '))) return highlight('bash', source);
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    if (!lines[i].startsWith('$ ')) {
      out.push(esc(lines[i]));
      continue;
    }
    const command = [lines[i].slice(2)];
    while (/\\$/.test(lines[i]) && i + 1 < lines.length) command.push(lines[++i]);
    out.push(`<span class="tok-prompt">$ </span>${highlight('bash', command.join('\n'))}`);
  }
  return out.join('\n');
}

/**
 * Renders one code block as figure.code.
 * options: reply (the JSON reply of an exchange), title (caption text), bare (no caption bar).
 */
function renderCode(lang, source, options = {}) {
  lang = (lang || '').trim().split(/\s+/)[0].toLowerCase();
  source = source.replace(/^\n+|\s+$/g, '');
  const shell = SHELL.has(lang);
  let body;
  if (shell) body = highlightShell(source);
  else if (HLJS_LANG[lang]) body = highlight(HLJS_LANG[lang], source);
  else body = esc(source);
  const label = options.title ?? (options.reply ? 'Reply' : shell ? 'Shell' : lang in CAPTION ? CAPTION[lang] : lang);
  const caption = label && !options.bare
    ? `<figcaption><span>${esc(label)}</span><button type="button" hidden data-copy>Copy</button></figcaption>`
    : '';
  const dataLang = shell ? 'console' : lang || 'text';
  return `<figure class="code${options.reply ? ' reply' : ''}">${caption}`
    + `<pre tabindex="0" aria-label="${esc(label ? `${label} code` : 'Code')}" data-lang="${esc(dataLang)}"><code>${body}</code></pre></figure>`;
}

const renderExchange = (command, reply) =>
  `<div class="exchange">\n${renderCode(command.lang, command.text)}\n${renderCode('json', reply.text, { reply: true })}\n</div>\n`;

// ---------- markdown ----------

function frontMatter(source, file) {
  const m = /^---\r?\n([\s\S]*?)\r?\n---[ \t]*(?:\r?\n|$)/.exec(source);
  const data = {};
  if (!m) return { data, body: source };
  let key = null;
  for (const line of m[1].split(/\r?\n/)) {
    const kv = /^([A-Za-z_][\w-]*):\s*(.*)$/.exec(line);
    if (kv) {
      key = kv[1];
      let value = kv[2].trim();
      if (/^[>|][+-]?$/.test(value)) value = '';
      else if (/^"(.*)"$/.test(value)) value = JSON.parse(value);
      else if (/^'(.*)'$/.test(value)) value = value.slice(1, -1).replace(/''/g, "'");
      data[key] = value;
    } else if (key && /^\s+\S/.test(line)) {
      data[key] = `${data[key]} ${line.trim()}`.trim();
    } else if (line.trim()) {
      errors.push(`${file}: can't read this front matter line: ${line}`);
    }
  }
  for (const k of Object.keys(data)) {
    if (k !== 'title' && k !== 'description') errors.push(`${file}: front matter may hold only title and description, found "${k}"`);
  }
  return { data, body: source.slice(m[0].length) };
}

function slugger() {
  const seen = new Map();
  return (text) => {
    const slug = text.toLowerCase().trim().replace(/[^\p{L}\p{N}\s_-]/gu, '').replace(/\s/g, '-') || 'section';
    const n = seen.get(slug) ?? 0;
    seen.set(slug, n + 1);
    return n ? `${slug}-${n}` : slug;
  };
}

/** Replaces a shell fence that is followed directly by a json fence with one exchange block. */
function pairExchanges(tokens) {
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    if (t.type === 'code' && SHELL.has((t.lang || '').trim().toLowerCase())) {
      let j = i + 1;
      while (tokens[j]?.type === 'space') j++;
      const next = tokens[j];
      if (next?.type === 'code' && (next.lang || '').trim().toLowerCase() === 'json') {
        tokens.splice(i, j - i + 1, { type: 'html', block: true, pre: false, raw: '', text: renderExchange(t, next) });
      }
    } else if (t.type === 'list') {
      for (const item of t.items) pairExchanges(item.tokens);
    } else if (t.type === 'blockquote') {
      pairExchanges(t.tokens);
    }
  }
}

/**
 * Renders one page's markdown body. `page.file` is the docs-relative path. Fills page.toc,
 * page.anchors, page.links (links to check once every page is rendered), and page.assets.
 */
function renderMarkdown(body, page, pages) {
  const slug = slugger();
  const dir = posix.dirname(page.file);
  page.toc = [];
  page.anchors = new Set();
  page.links = [];
  page.assets = new Set();

  const repoUrl = (repoRel) => `${REPO_URL}/${posix.extname(repoRel) ? 'blob' : 'tree'}/${BRANCH}/${repoRel}`;

  function rewrite(href, isImage) {
    if (/^([a-z][a-z0-9+.-]*:|\/\/)/i.test(href)) return href;
    if (href.startsWith('#')) {
      page.links.push({ to: page.file, hash: href.slice(1), href });
      return href;
    }
    if (href.startsWith('/')) {
      errors.push(`${page.file}: link "${href}" starts with "/". Use a relative link, so that it also works on GitHub.`);
      return href;
    }
    const [rel, hash = ''] = href.split('#');
    const target = posix.normalize(posix.join(dir, decodeURI(rel)));
    const suffix = hash ? `#${hash}` : '';
    if (target.startsWith('..')) return repoUrl(posix.normalize(posix.join(DOCS_IN_REPO, target))) + suffix;
    if (pages.has(target)) {
      if (hash) page.links.push({ to: target, hash, href });
      return url(pagePath(target)) + suffix;
    }
    const onDisk = path.join(DOCS, target);
    if (target.endsWith('.md')) {
      if (page.navFiles.has(target)) {
        missing.push(`${page.file}: link "${href}" points at a page that isn't written yet`);
        return url(pagePath(target)) + suffix;
      }
      // A markdown file that isn't a site page, such as a design document: read it on GitHub.
      if (fs.existsSync(onDisk)) return repoUrl(`${DOCS_IN_REPO}/${target}`) + suffix;
      missing.push(`${page.file}: link "${href}" points at a file that doesn't exist`);
      return href;
    }
    if (fs.existsSync(onDisk) && fs.statSync(onDisk).isFile()) {
      page.assets.add(target);
      return url(`docs/${target}`) + suffix;
    }
    missing.push(`${page.file}: ${isImage ? 'image' : 'link'} "${href}" points at a file that doesn't exist`);
    return href;
  }

  const marked = new Marked({ gfm: true });
  marked.use({
    renderer: {
      heading({ tokens, depth }) {
        const html = this.parser.parseInline(tokens);
        if (depth === 1) {
          errors.push(`${page.file}: a second level-1 heading ("${plain(html)}"). A page has one, and it comes from the front matter title.`);
        }
        const id = slug(plain(html));
        page.anchors.add(id);
        if (depth === 2) page.toc.push({ id, html });
        const inner = depth <= 3 ? `<a class="anchor" href="#${id}">${html}</a>` : html;
        return `<h${depth} id="${id}">${inner}</h${depth}>\n`;
      },
      code({ text, lang }) {
        return `${renderCode(lang, text)}\n`;
      },
      blockquote({ tokens }) {
        const first = tokens[0]?.type === 'paragraph' ? tokens[0].tokens?.[0] : null;
        const label = first?.type === 'strong' ? /^(Note|Warning):?$/.exec(first.text.trim()) : null;
        if (!label) return false;
        return `<div class="note${label[1] === 'Warning' ? ' warn' : ''}">\n${this.parser.parse(tokens)}</div>\n`;
      },
      html({ text, raw }) {
        // Exchange blocks arrive here with no raw source. Anything else is HTML in the markdown.
        if (raw === '') return text;
        errors.push(`${page.file}: raw HTML in markdown (${raw.trim().slice(0, 60)}). The docs are plain CommonMark.`);
        return esc(raw);
      },
    },
  });

  const tokens = marked.lexer(body);
  // Drop a leading h1: the page's h1 comes from the front matter title.
  const first = tokens.findIndex((t) => t.type !== 'space');
  if (first >= 0 && tokens[first].type === 'heading' && tokens[first].depth === 1) {
    page.bodyTitle = tokens[first].text;
    tokens.splice(first, 1);
  }
  pairExchanges(tokens);
  marked.walkTokens(tokens, (t) => {
    if (t.type === 'link' || t.type === 'image') t.href = rewrite(t.href, t.type === 'image');
  });
  let html = marked.parser(tokens);

  // Tables scroll inside a focusable wrapper, labelled by the nearest heading above.
  let heading = page.title;
  html = html.replace(/<h[2-6] id="[^"]*">([\s\S]*?)<\/h[2-6]>|<table>|<\/table>/g, (m, inner) => {
    if (m === '<table>') return `<div class="tablewrap" role="region" aria-label="${esc(heading)}" tabindex="0"><table>`;
    if (m === '</table>') return '</table></div>';
    heading = plain(inner);
    return m;
  });
  return html;
}

/** Splits a rendered page into search entries: the introduction, then one per h2 or h3. */
function searchEntries(page) {
  const entries = [];
  const text = (html) => plain(html.replace(/<figcaption>[\s\S]*?<\/figcaption>/g, ' ').replace(/<\/(p|li|td|th|pre|h\d|figure|div)>/g, ' $&'));
  const re = /<h([23]) id="([^"]*)">([\s\S]*?)<\/h\1>/g;
  let last = 0;
  let current = { u: pagePath(page.file), p: page.title, h: '', lead: page.description };
  let m;
  const close = (end) => {
    const t = `${current.lead ? `${current.lead} ` : ''}${text(page.html.slice(last, end))}`.trim();
    if (t || !current.h) entries.push({ u: current.u, p: current.p, h: current.h, t });
  };
  while ((m = re.exec(page.html))) {
    close(m.index);
    current = { u: `${pagePath(page.file)}#${m[2]}`, p: page.title, h: plain(m[3]) };
    last = m.index + m[0].length;
  }
  close(page.html.length);
  return entries;
}

// ---------- navigation ----------

function loadNav() {
  const nav = JSON.parse(read(path.join(SITE, 'nav.json')));
  const order = [nav.index, ...nav.groups.flatMap((g) => g.pages)];
  const dupes = order.filter((f, i) => order.indexOf(f) !== i);
  if (dupes.length) fail(dupes.map((f) => `nav.json lists ${f} more than once`));
  const groupOf = new Map();
  for (const g of nav.groups) for (const f of g.pages) groupOf.set(f, g);
  return { ...nav, order, groupOf };
}

function listMarkdown(dir, prefix = '') {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const rel = prefix ? `${prefix}/${e.name}` : e.name;
    if (e.isDirectory()) return listMarkdown(path.join(dir, e.name), rel);
    return e.name.endsWith('.md') ? [rel] : [];
  }).sort();
}

const globToRegExp = (glob) => new RegExp(`^${glob.split('*').map((s) => s.replace(/[.+?^${}()|[\]\\]/g, '\\$&')).join('[^/]*')}$`);

function lockup(group) {
  return group.lockup ? `<span class="lockup">uipilot<i>${esc(group.lockup)}</i></span>` : esc(group.title);
}

function sidebar(nav, pages, current) {
  const link = (file) => {
    const p = pages.get(file);
    if (!p) return '';
    const here = file === current ? ' aria-current="page"' : '';
    return `<li><a href="${url(pagePath(file))}"${here}>${esc(p.title)}</a></li>`;
  };
  const groups = nav.groups.map((g) => {
    const items = g.pages.map(link).filter(Boolean);
    if (!items.length) return '';
    return `<li><div class="grp">${lockup(g)}</div>\n<ul>\n${items.join('\n')}\n</ul>\n</li>`;
  });
  return `<ul class="ax">\n${link(nav.index)}\n${groups.filter(Boolean).join('\n')}\n</ul>`;
}

/** The header navigation. `section` is "docs", a group id, or null on the home page. */
function siteNav(nav, pages, section, docsUrl) {
  const items = [];
  const item = (label, href, on) => items.push(`        <li><a href="${href}"${on ? ' aria-current="true"' : ''}>${esc(label)}</a></li>`);
  item('Docs', docsUrl, section === 'docs');
  for (const g of nav.groups) {
    if (!g.header) continue;
    const first = g.pages.find((f) => pages.has(f)) ?? g.pages[0];
    item(g.header, url(pagePath(first)), section === g.id);
  }
  item('GitHub', REPO_URL, false);
  return items.join('\n');
}

// ---------- fonts ----------

/** Copies the font files and returns @font-face rules, with each unicode-range from the package. */
function fonts() {
  const sets = [
    ['Atkinson Hyperlegible Next', 'atkinson-hyperlegible-next', ['wght.css', 'wght-italic.css']],
    ['Atkinson Hyperlegible Mono', 'atkinson-hyperlegible-mono', ['wght.css']],
  ];
  const rules = [];
  for (const [family, pkg, sheets] of sets) {
    const dir = path.join(SITE, 'node_modules', '@fontsource-variable', pkg);
    if (!fs.existsSync(dir)) fail([`Fonts are not installed. Run "npm ci" in site/ first.`]);
    for (const sheet of sheets) {
      for (const block of read(path.join(dir, sheet)).match(/@font-face\s*\{[^}]*\}/g) ?? []) {
        const get = (prop) => new RegExp(`${prop}:\\s*([^;]+);`).exec(block)?.[1].trim();
        const file = /url\(\.\/files\/([^)]+\.woff2)\)/.exec(block)?.[1];
        if (!file) continue;
        fs.mkdirSync(path.join(OUT, 'fonts'), { recursive: true });
        fs.copyFileSync(path.join(dir, 'files', file), path.join(OUT, 'fonts', file));
        rules.push(`@font-face{font-family:"${family}";font-style:${get('font-style')};font-weight:${get('font-weight')};`
          + `font-display:swap;src:url("../fonts/${file}") format("woff2");unicode-range:${get('unicode-range')}}`);
      }
      fs.copyFileSync(path.join(dir, 'LICENSE'), path.join(OUT, 'fonts', `${pkg}-LICENSE.txt`));
    }
  }
  return `/* Atkinson Hyperlegible Next and Mono, SIL Open Font License 1.1. Self-hosted: see fonts/*-LICENSE.txt. */\n${rules.join('\n')}\n`;
}

// ---------- the build ----------

function main() {
  const started = Date.now();
  const nav = loadNav();
  const facts = cargoFacts();

  // 1. Which files are pages?
  const onDisk = listMarkdown(DOCS);
  const excluded = (nav.exclude ?? []).map(globToRegExp);
  const navFiles = new Set(nav.order);
  for (const f of nav.order) {
    if (!onDisk.includes(f)) missing.push(`nav.json lists ${DOCS_IN_REPO}/${f}, but the file doesn't exist`);
  }
  for (const f of onDisk) {
    if (!navFiles.has(f) && !excluded.some((re) => re.test(f))) {
      missing.push(`${DOCS_IN_REPO}/${f} is not in nav.json. Add it to a group, or to "exclude"`);
    }
  }

  // 2. Read every page, so that titles are known before any page is rendered.
  const pages = new Map();
  for (const file of nav.order.filter((f) => onDisk.includes(f))) {
    const source = read(path.join(DOCS, file));
    const { data, body } = frontMatter(source, file);
    const h1 = /^\s*#\s+(.+?)\s*#*\s*$/m.exec(body.split(/^##\s/m)[0]);
    const title = data.title || (h1 ? plain(new Marked().parseInline(h1[1])) : '');
    if (!title) errors.push(`${file}: no title. Add front matter with title and description.`);
    if (!data.description) missing.push(`${file}: no description in the front matter`);
    pages.set(file, { file, source, body, title, description: data.description || '', navFiles, group: nav.groupOf.get(file) ?? null });
  }

  fs.rmSync(OUT, { recursive: true, force: true });
  fs.mkdirSync(OUT, { recursive: true });

  // 3. Render the markdown.
  const inline = new Marked({ gfm: true });
  for (const page of pages.values()) {
    page.html = renderMarkdown(page.body, page, pages);
    page.descriptionHtml = page.description ? inline.parseInline(page.description) : '';
    page.descriptionText = plain(page.descriptionHtml);
    if (page.bodyTitle && plain(inline.parseInline(page.bodyTitle)) !== page.title) {
      errors.push(`${page.file}: the level-1 heading "${page.bodyTitle}" differs from the front matter title "${page.title}"`);
    }
  }
  for (const page of pages.values()) {
    for (const link of page.links) {
      if (!pages.get(link.to).anchors.has(decodeURIComponent(link.hash))) {
        missing.push(`${page.file}: link "${link.href}" points at a heading that ${link.to === page.file ? 'this page' : link.to} doesn't have`);
      }
    }
  }

  if (errors.length) fail(errors);
  if (missing.length) {
    if (!ALLOW_MISSING) fail([...missing, 'Pass --allow-missing to build anyway while pages are being written.']);
    console.warn(`warning: building with ${missing.length} problem(s), because of --allow-missing:\n${missing.map((l) => `  - ${l}`).join('\n')}\n`);
  }

  // 4. Static files: fonts, stylesheet, script, icons.
  const css = fonts() + read(path.join(SITE, 'assets', 'site.css'));
  const js = read(path.join(SITE, 'assets', 'site.js'));
  const stamp = (content) => crypto.createHash('sha256').update(content).digest('hex').slice(0, 10);
  write('assets/site.css', css);
  write('assets/site.js', js);
  for (const [from, to] of [['favicon.svg', 'favicon.svg'], ['favicon-32.png', 'favicon-32.png'],
    ['apple-touch-icon.png', 'apple-touch-icon.png'], ['og.png', 'assets/og.png']]) {
    fs.copyFileSync(path.join(SITE, 'assets', from), path.join(OUT, to));
  }

  const layout = read(path.join(SITE, 'templates', 'layout.html'));
  const ordered = nav.order.filter((f) => pages.has(f)).map((f) => pages.get(f));
  // While the index is unwritten (--allow-missing), "Docs" leads to the first page there is.
  const docsUrl = url(pagePath(pages.has(nav.index) || !ordered.length ? nav.index : ordered[0].file));
  const shared = {
    base: BASE,
    css_url: `${url('assets/site.css')}?v=${stamp(css)}`,
    js_url: `${url('assets/site.js')}?v=${stamp(js)}`,
    docs_url: docsUrl,
    repo_url: REPO_URL,
  };
  const ogImage = [
    `<meta property="og:image" content="${absolute('assets/og.png')}">`,
    '<meta property="og:image:width" content="1200">',
    '<meta property="og:image:height" content="630">',
    '<meta property="og:image:alt" content="uipilot. Drive your egui or GPUI app by its structure, not its pixels.">',
    '<meta name="twitter:card" content="summary_large_image">',
  ].join('\n');
  const shell = (vars) => fill(layout, { ...shared, head_extra: '', body_class: '', ...vars }, 'layout.html');

  // 5. Documentation pages.
  const docTemplate = read(path.join(SITE, 'templates', 'doc.html'));
  ordered.forEach((page, i) => {
    const prev = ordered[i - 1];
    const next = ordered[i + 1];
    const pager = [
      prev ? `<a class="prev" href="${url(pagePath(prev.file))}"><small>Previous</small>${esc(prev.title)}</a>` : '',
      next ? `<a class="next" href="${url(pagePath(next.file))}"><small>Next</small>${esc(next.title)}</a>` : '',
    ].filter(Boolean).join('\n');
    const toc = page.toc.length
      ? `  <aside class="toc" aria-labelledby="toc-h">\n    <h2 id="toc-h">On this page</h2>\n    <ul class="ax">\n      <li>\n        <ul>\n${
        page.toc.map((t) => `          <li><a href="#${t.id}">${t.html}</a></li>`).join('\n')}\n        </ul>\n      </li>\n    </ul>\n  </aside>`
      : '';
    const body = fill(docTemplate, {
      crumbs: page.group ? `<a href="${docsUrl}">Docs</a> / ${esc(page.group.title)}` : 'Docs',
      h1: esc(page.title),
      lede: page.descriptionHtml ? `    <p class="lede">${page.descriptionHtml}</p>` : '',
      content: page.html,
      pager: pager ? `    <nav class="pager" aria-label="Pages">\n${pager}\n    </nav>` : '',
      markdown_url: url(rawPath(page.file)),
      edit_url: `${REPO_URL}/edit/${BRANCH}/${DOCS_IN_REPO}/${page.file}`,
      sidebar: sidebar(nav, pages, page.file),
      toc,
    }, 'doc.html');
    write(pageFile(page.file), shell({
      title: esc(`${page.title} | uipilot`),
      og_title: esc(page.title),
      og_type: 'article',
      description: esc(page.descriptionText),
      head_links: `<link rel="canonical" href="${absolute(pagePath(page.file))}">\n`
        + `<link rel="alternate" type="text/markdown" href="${url(rawPath(page.file))}">`,
      og_extra: `<meta property="og:url" content="${absolute(pagePath(page.file))}">\n${ogImage}`,
      body_class: ' class="doc"',
      site_nav: siteNav(nav, pages, page.group && page.group.header ? page.group.id : 'docs', docsUrl),
      body,
    }));
    // The raw markdown sits next to the page, and so do the files it links to.
    write(rawPath(page.file), page.source);
    for (const asset of page.assets) {
      fs.mkdirSync(path.dirname(path.join(OUT, 'docs', asset)), { recursive: true });
      fs.copyFileSync(path.join(DOCS, asset), path.join(OUT, 'docs', asset));
    }
  });

  // 6. Home page and 404.
  const linkTo = (file, kind, where) => {
    if (!navFiles.has(file)) fail([`${where}: {{${kind}:${file}}} names a page that isn't in nav.json`]);
    return url(kind === 'md_url' ? rawPath(file) : pagePath(file));
  };
  const homeVars = {
    ...shared,
    version_minor: facts.minor,
    egui_version: facts.egui,
    gpui_version: facts.gpui,
    page_count: String(ordered.length),
    mosaic: `data:image/png;base64,${fs.readFileSync(path.join(SITE, 'assets', 'mosaic.png')).toString('base64')}`,
    inspector_rects: inspector.rects(),
    inspector_tree: inspector.tree(),
    inspector_details: inspector.details(renderCode),
  };
  // Templates also take {{url:page.md}}, {{md_url:page.md}}, and {{#code lang [title="..."] [reply] [bare]}} blocks.
  const template = (name, vars) => read(path.join(SITE, 'templates', name)).replace(
    /\{\{#code ([^}]*)\}\}\n([\s\S]*?)\n\{\{\/code\}\}|\{\{(url|md_url):([^}]+)\}\}|\{\{([a-z0-9_]+)\}\}/g,
    (m, codeArgs, code, kind, file, key) => {
      if (codeArgs !== undefined) {
        const title = /title="([^"]*)"/.exec(codeArgs)?.[1];
        const words = codeArgs.replace(/title="[^"]*"/, '').trim().split(/\s+/);
        return renderCode(words[0], fill(code, vars, name), { title, reply: words.includes('reply'), bare: words.includes('bare') });
      }
      if (kind) return linkTo(file, kind, name);
      if (!(key in vars)) throw new Error(`${name}: unknown template variable ${m}`);
      return vars[key];
    },
  );
  write('index.html', shell({
    title: esc(SITE_TITLE),
    og_title: esc(SITE_TITLE),
    og_type: 'website',
    description: esc(SITE_DESCRIPTION),
    head_links: `<link rel="canonical" href="${absolute('')}">\n`
      + `<link rel="alternate" type="text/plain" title="llms.txt" href="${url('llms.txt')}">`,
    og_extra: `<meta property="og:url" content="${absolute('')}">\n${ogImage}`,
    head_extra: `<style>\n${inspector.css()}\n</style>`,
    site_nav: siteNav(nav, pages, null, docsUrl),
    body: template('home.html', homeVars),
  }));
  write('404.html', shell({
    title: 'Page not found | uipilot',
    og_title: 'Page not found',
    og_type: 'website',
    description: 'This address has no page on the uipilot site.',
    head_links: '<meta name="robots" content="noindex">',
    og_extra: '',
    site_nav: siteNav(nav, pages, null, docsUrl),
    body: template('404.html', shared),
  }));

  // 7. Search index.
  write('search.json', JSON.stringify(ordered.flatMap(searchEntries)));

  // 8. For agents: llms.txt indexes the raw markdown, and llms-full.txt holds all of it.
  const entry = (p) => `- [${p.title}](${absolute(rawPath(p.file))})${p.description ? `: ${p.description}` : ''}`;
  const index = pages.get(nav.index);
  const llms = [
    '# uipilot',
    '',
    `> ${SITE_DESCRIPTION}`,
    '',
    `uipilot is a family of Rust crates, formerly named egui_agent and gpui_agent: \`uipilot_egui\` for egui and eframe apps, \`uipilot_gpui\` for GPUI apps, and the \`uipilot\` tools crate, which installs the \`uipilot\` command-line client and the \`uipilot-mcp\` MCP server. Both integrations speak one wire protocol. The current release is ${facts.version}.`,
    '',
    `Every link below is the Markdown source of one documentation page. The same page as HTML has \`.html\` in place of \`.md\`. All pages in one file: ${absolute('llms-full.txt')}`,
    '',
    ...(index ? ['## Docs', '', entry(index), ''] : []),
    ...nav.groups.flatMap((g) => {
      const list = g.pages.filter((f) => pages.has(f)).map((f) => entry(pages.get(f)));
      return list.length ? [`## ${g.lockup ? `uipilot${g.lockup}` : g.title}`, '', ...list, ''] : [];
    }),
    '## Optional',
    '',
    `- [Source repository](${REPO_URL}): the crates, the two demo apps, and the design documents`,
    `- [Changelog](${REPO_URL}/blob/${BRANCH}/CHANGELOG.md): what changed in each release`,
    '',
  ];
  write('llms.txt', llms.join('\n'));
  const full = ordered.map((p) => {
    const { body } = frontMatter(p.source, p.file);
    const text = body.replace(/^\s*#\s+.+\n/, '').trim();
    return `# ${p.title}\n\nSource: ${absolute(rawPath(p.file))}\n\n${p.description ? `${p.description}\n\n` : ''}${text}\n`;
  });
  write('llms-full.txt', [
    `# uipilot documentation\n\n> ${SITE_DESCRIPTION}\n\nThis file holds all ${ordered.length} documentation pages of ${absolute('')} in reading order, release ${facts.version}. Each page starts with a level-1 heading and a "Source" line. Relative links in a page are relative to its source address. The index of pages is ${absolute('llms.txt')}\n`,
    ...full,
  ].join('\n---\n\n'));

  // 9. Sitemap, robots.txt, and the files GitHub Pages reads.
  const locs = ['', ...ordered.map((p) => pagePath(p.file))];
  write('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${
    locs.map((l) => `  <url><loc>${esc(absolute(l))}</loc></url>`).join('\n')}\n</urlset>\n`);
  write('robots.txt', `User-agent: *\nAllow: /\n\nSitemap: ${absolute('sitemap.xml')}\n`);
  write('.nojekyll', '');
  // A custom domain is served at the root. A build for a sub-path is a preview, so it gets no CNAME.
  const host = new URL(SITE_URL).hostname;
  const cname = BASE === '/' && !/^(localhost|127\.0\.0\.1)$|\.github\.io$/.test(host);
  if (cname) write('CNAME', `${host}\n`);

  console.log(`built ${ordered.length} of ${nav.order.length} pages and the home page into ${path.relative(process.cwd(), OUT) || '.'}`
    + ` in ${Date.now() - started} ms (${SITE_URL}${BASE}${cname ? ', CNAME written' : ', no CNAME'})`);
}

main();
