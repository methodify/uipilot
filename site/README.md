# uipilot site

This directory builds the site at <https://ui-pilot.dev/>: a hand-built home page, and one page
for each markdown file of the user documentation in `../docs/`.

The markdown in `../docs/` is the source of truth. It must read well raw, on GitHub, and to a
language model, so the build takes plain CommonMark with GFM tables and needs no HTML and no
shortcodes. `DESIGN.md` specifies the look and the markdown-to-HTML contract. If a page and
`DESIGN.md` disagree, `DESIGN.md` is right.

## Build and preview

You need Node.js 20 or later.

```sh
cd site
npm ci
npm run build     # writes site/dist/
npm run serve     # builds, then serves dist/ at http://localhost:4173/
npm run dev       # the same, builds again on every change, and allows missing pages
```

The build stops with a list of problems when any of these is true:

- `nav.json` names a page whose file doesn't exist.
- A markdown file under `docs/` is in neither a group nor the `exclude` list of `nav.json`.
- A link points at a page, a heading, or a file that doesn't exist.
- A page has no `description`.
- A page holds raw HTML, front matter keys other than `title` and `description`, or a second
  level-1 heading.

Pass `--allow-missing` to turn the first four into warnings while pages are being written:
`npm run build -- --allow-missing`. The deployment never passes it.

### Settings

Two settings form every URL. Set them as environment variables or as options.

| Setting | Option | Default | Meaning |
|---|---|---|---|
| `BASE` | `--base=` | `/` | The path the site is served under, such as `/uipilot/` |
| `SITE_URL` | `--site-url=` | `https://ui-pilot.dev` | The origin, used for canonical links, `sitemap.xml`, `llms.txt`, and Open Graph tags |
| `DOCS_DIR` | `--docs=` | `../docs` | The markdown to render |
| `OUT_DIR` | `--out=` | `dist` | The output directory. The build deletes it first |
| `PORT` | `--port=` | `4173` | The port of `serve.mjs` |

To preview the site as a project page under a sub-path:

```sh
node serve.mjs --base=/uipilot/ --site-url=https://methodify.github.io
```

The build writes a `CNAME` file that holds the host of `SITE_URL` only when `BASE` is `/` and the
host is not `localhost` or a `github.io` address. The domain `ui-pilot.dev` has a hyphen. The
brand and the crates don't.

### What the build writes

| Path in `dist/` | Content |
|---|---|
| `index.html` | The home page, from `templates/home.html` |
| `docs/index.html`, `docs/<group>/<page>.html` | One page for each markdown file in `nav.json` |
| `docs/index.md`, `docs/<group>/<page>.md` | The raw markdown, next to each page |
| `llms.txt` | Every page with its one-line description and a link to its raw markdown |
| `llms-full.txt` | All pages in one file, in reading order |
| `search.json` | The search index: one entry for each `h2` or `h3` section |
| `404.html`, `sitemap.xml`, `robots.txt`, `CNAME`, `.nojekyll` | What GitHub Pages and crawlers read |
| `assets/`, `fonts/`, `favicon.svg`, `favicon-32.png`, `apple-touch-icon.png` | The stylesheet, the script, the Open Graph image, the fonts with their licences, and the icons |

The built site makes no request to another origin. The fonts come from the
`@fontsource-variable` packages at build time and ship as files. The stylesheet and the script
are one file each, and their URLs carry a content hash.

## Files

| File | Role |
|---|---|
| `build.mjs` | The whole generator |
| `serve.mjs` | The preview server. It serves `/page` from `page.html` and unknown paths from `404.html`, as GitHub Pages does |
| `nav.json` | The sidebar: the index page, the groups, their pages in order, and the files to leave out |
| `inspector.mjs` | The data of the home page inspector: the nodes, their rectangles, and their commands |
| `templates/layout.html` | The shell of every page: `head`, header, footer |
| `templates/doc.html` | The docs shell: article, sidebar, "On this page" |
| `templates/home.html`, `templates/404.html` | The two hand-built pages |
| `assets/site.css` | The stylesheet, including the design tokens |
| `assets/site.js` | The theme button, the copy buttons, and search. Every page works without it |
| `assets/og.html` | The source of `assets/og.png`. It isn't copied to `dist/` |
| `DESIGN.md`, `mock/` | The identity and the two reference mocks it was approved from |

## Add or move a page

1. Write `docs/<group>/<name>.md`. Start it with front matter that holds `title` and
   `description` and nothing else:

   ```text
   ---
   title: Test a GPUI app
   description: Run a headless GPUI application in a test and drive it with commands.
   ---
   ```

   The title becomes the `h1`, the sidebar link, and the pager label. The description becomes
   the lede under the `h1`, the `meta` description, and the line in `llms.txt`. Don't repeat the
   title as a `#` heading. If you do, it must equal the title, and the build drops it.
2. Add the path to a group in `nav.json`. The order in the file is the order of the sidebar, of
   the pager, and of `llms-full.txt`.
3. Link between pages with relative links that end in `.md`, such as `../guide/cli.md#verbs`.
   The build turns them into links to the built pages and checks every target and anchor. A
   relative link that leaves `docs/`, or that points at a markdown file in `exclude`, becomes a
   link to the file on GitHub.
4. Run `npm run build`.

A markdown file under `docs/` that isn't a site page, such as a design document, goes in the
`exclude` list of `nav.json`. An entry may use `*` for any run of characters within one path
segment.

The header navigation follows `nav.json` too. A group with a `header` label gets a header link to
its first page. A group with a `lockup` is titled with the crate lockup in the sidebar.

### What markdown turns into

`DESIGN.md` has the full table under "What the build emits". The parts that affect how you write:

- A fenced block with the language `console`, `sh`, `bash`, or `shell` is a shell block. A line
  that starts with `$ ` is a command, and the copy button copies commands only.
- A shell block followed directly by a `json` block, with nothing between them, is drawn as a
  command with its reply.
- `rust`, `toml`, `json`, and shell blocks are highlighted at build time. Any other language
  gets its name as the caption and no highlighting. `text`, or no language, gets no caption.
- A blockquote that starts with `**Note:**` or `**Warning:**` becomes a note or a warning.
- A relative link to an image or another file under `docs/` copies that file to `dist/`.

## The home page

`templates/home.html` holds the copy. It uses three forms that `build.mjs` fills in:

| Form | Becomes |
|---|---|
| `{{url:guide/cli.md}}`, `{{md_url:index.md}}` | The address of a docs page, or of its raw markdown. The page must be in `nav.json` |
| `{{#code rust}}` ... `{{/code}}` | A highlighted code block. After the language you may add `title="Cargo.toml"`, `reply`, or `bare` |
| `{{version_minor}}`, `{{egui_version}}`, `{{gpui_version}}`, `{{page_count}}`, `{{base}}`, `{{repo_url}}` | Values that the build reads from the workspace `Cargo.toml` files and from `nav.json` |

The version numbers on the home page come from the `Cargo.toml` files, so they follow a release
without an edit. The sentence about the first crates.io release and the limits note are written
by hand: check them at each release.

Every command and code sample on the home page, and every command in `inspector.mjs`, is real
syntax. Check each one against the source when you change it.

## Design tokens

The tokens are CSS custom properties at the top of `assets/site.css`. `DESIGN.md` gives the
meaning and the contrast ratio of each one.

| Group | Tokens | Where |
|---|---|---|
| Colour, light | `--paper`, `--raised`, `--sunk`, `--ink`, `--ink-2`, `--rule`, `--rule-strong`, `--trace`, `--trace-bg`, `--trace-on-shot`, `--link`, `--note`, `--warn`, `--tok-string`, `--tok-number`, `--tok-comment` | `:root` |
| Colour, dark | The same names | Twice: under `@media (prefers-color-scheme:dark)` for `:root:not([data-theme="light"])`, and under `:root[data-theme="dark"]` for the theme button |
| Type | `--font-sans`, `--font-mono` | `:root` |
| Spacing | `--s1` to `--s8`: 0.25, 0.5, 0.75, 1, 1.5, 2, 3, and 4.5rem | `:root` |
| Shape | `--radius-control`: 4px, for things you press. Structure has square corners | `:root` |
| Layout | `--page` (70rem, and 82rem on `body.doc`), `--gutter` (trunk to text), `--row` (height of one outline row), `--h2-size` | `:root`, and overridden by the component that needs another value |

When you change a dark colour, change it in both places. When you change any colour, compute its
contrast again and update the table in `DESIGN.md`.

Three colours also appear outside the stylesheet, as fixed values: in `assets/favicon.svg`, in
the two `theme-color` tags of `templates/layout.html`, and in `assets/og.html`.

The build prepends the `@font-face` rules to the stylesheet. It reads each `unicode-range` from
the font packages, so a browser fetches a subset only when a page uses it. The per-node rules of
the inspector are written into the home page only, from `inspector.mjs`.

## Images

`assets/og.png`, `assets/favicon-32.png`, and `assets/apple-touch-icon.png` are checked in,
because the build has no browser. They were rendered once with headless Chrome. To render the
Open Graph image again after you change `assets/og.html`, run this after `npm ci`, because the
page loads the fonts from `node_modules/`:

```sh
google-chrome --headless --hide-scrollbars --window-size=1200,630 \
    --screenshot=assets/og.png assets/og.html
```

The two icons are the mark from `DESIGN.md` at 32 and 180 pixels, in the light-theme colours.
`assets/mosaic.png` is the 48 by 34 pixel picture in the inspector. The rectangles in
`inspector.mjs` are measured in its pixels.

## Deployment

`.github/workflows/pages.yml` builds and deploys on every push to `master` that touches `docs/`,
`site/`, or a `Cargo.toml`, and on a manual run. In the repository settings, Pages must use
"GitHub Actions" as its source, and the custom domain must be `ui-pilot.dev`.

## Dependencies

Four packages, pinned to exact versions in `package.json` and locked in `package-lock.json`:
`marked` (markdown), `highlight.js` (highlighting at build time), and the two
`@fontsource-variable` packages for Atkinson Hyperlegible Next and Mono (SIL Open Font
License 1.1). None of them runs in the browser.
