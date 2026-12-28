#!/usr/bin/env node
// Previews site/dist/ on http://localhost:4173 under the same BASE the build used.
//
//   node serve.mjs [--watch] [--port=4173] [build options, such as --allow-missing or --base=/uipilot/]
//
// It builds first. With --watch it builds again when the docs, the templates, or the assets
// change. It behaves like GitHub Pages where that matters: a directory serves its index.html,
// "/page" serves "/page.html", and an unknown path serves 404.html with status 404.

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const SITE = path.dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const watch = args.includes('--watch');
const port = Number(args.find((a) => a.startsWith('--port='))?.slice(7) ?? process.env.PORT ?? 4173);
const buildArgs = args.filter((a) => a !== '--watch' && !a.startsWith('--port='));
const option = (name, env, fallback) => buildArgs.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3) ?? process.env[env] ?? fallback;
const BASE = `/${option('base', 'BASE', '/')}/`.replace(/\/{2,}/g, '/');
const OUT = path.resolve(option('out', 'OUT_DIR', path.join(SITE, 'dist')));
const DOCS = path.resolve(option('docs', 'DOCS_DIR', path.join(SITE, '..', 'docs')));

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8', '.md': 'text/markdown; charset=utf-8', '.txt': 'text/plain; charset=utf-8',
  '.xml': 'application/xml; charset=utf-8', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2',
};

function build() {
  const result = spawnSync(process.execPath, [path.join(SITE, 'build.mjs'), ...buildArgs], { stdio: 'inherit' });
  return result.status === 0;
}

if (!build() && !watch) process.exit(1);

if (watch) {
  let timer = null;
  const again = (event, file) => {
    if (file && /(^|[\\/])(dist|node_modules)([\\/]|$)/.test(String(file))) return;
    clearTimeout(timer);
    timer = setTimeout(() => { console.log('\nchange seen, building again'); build(); }, 150);
  };
  for (const dir of [DOCS, SITE]) {
    if (fs.existsSync(dir)) fs.watch(dir, { recursive: true }, again);
  }
}

function resolve(urlPath) {
  if (!urlPath.startsWith(BASE)) return null;
  const rel = path.normalize(decodeURIComponent(urlPath.slice(BASE.length)));
  if (rel.startsWith('..')) return null;
  const file = path.join(OUT, rel);
  for (const candidate of [file, path.join(file, 'index.html'), `${file}.html`]) {
    if (fs.existsSync(candidate) && fs.statSync(candidate).isFile()) return candidate;
  }
  return null;
}

http.createServer((req, res) => {
  const { pathname } = new URL(req.url, 'http://localhost');
  if (pathname === '/' && BASE !== '/') {
    res.writeHead(302, { Location: BASE }).end();
    return;
  }
  let file = resolve(pathname);
  let status = 200;
  if (!file) {
    file = path.join(OUT, '404.html');
    status = 404;
    if (!fs.existsSync(file)) {
      res.writeHead(404, { 'Content-Type': 'text/plain' }).end('Not found, and the site is not built.\n');
      return;
    }
  }
  res.writeHead(status, { 'Content-Type': TYPES[path.extname(file)] ?? 'application/octet-stream', 'Cache-Control': 'no-store' });
  fs.createReadStream(file).pipe(res);
}).listen(port, () => console.log(`serving ${path.relative(process.cwd(), OUT) || '.'} at http://localhost:${port}${BASE}`));
