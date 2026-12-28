# uipilot site design

This file is the visual identity of the uipilot site at `https://ui-pilot.dev/`. It is the
specification for `site/build.mjs`, the templates, and the stylesheet. If a page and this file
disagree, this file is right.

Two mocks implement the identity as it was approved. The site that `build.mjs` produces adds three
things the mocks don't have: a search field in the header, the "If you are an agent" section on
the home page, and a script file in place of the inline script. The sections below describe
each one where it applies. Where a mock and the built site differ in wording or version numbers,
the templates are right.

The two mocks:

- `site/mock/home.html`: the home page.
- `site/mock/docs.html`: one documentation page, `docs/guide/cli.md`, in the docs shell.

Each mock holds the complete stylesheet in `<style id="site-css">`. Copy that block into the site's
stylesheet as it is. The `<style id="mock-fonts">` block only inlines the fonts so that a mock is
one file. The real build ships the fonts as files.

## Concept

The site is drawn the way uipilot sees an app: as an outline of named nodes, with one magenta
trace that marks the node that is selected, current, or focused.

The look comes from the subject. An accessibility inspector shows a tree with connector lines,
role names in small boxes, and a coloured rectangle over the element you picked. The site uses
those three things as its only ornament.

- **The outline.** One tree component draws the snapshot, the crate family, the docs sidebar, and
  the list of sections on a page. A trunk line runs down every page. The `h1` hangs from a filled
  square, and each `h2` hangs from an outlined square.
- **The trace.** Magenta means "this node": the selected row, the current page, the heading a
  link points at, and keyboard focus. Magenta has no other use.
- **Pixel and node.** A filled square stands for a pixel, which is what a screenshot holds. An
  outlined square stands for a node, which is what a snapshot holds. The wordmark, the mark, and
  the headings all use this pair.

## Signature element: the inspector

The home page opens with the task-list demo shown twice in one frame.

- The left pane is a coarse pixel mosaic: what a screenshot holds.
- The right pane is the snapshot outline: what `uipilot snapshot` holds.
- A third pane under both shows the command that acts on the selected node.

When a reader selects a node, its rectangle appears over the mosaic and the command changes. The
`task_count` node draws no rectangle, because it is app state that no screenshot contains.

Rules:

- The inspector appears once, on the home page, directly under the headline. No other page has it.
- It works without JavaScript. The nodes are radio inputs in a `form`, and CSS `:has()` shows the
  matching rectangle and command. The arrow keys move the selection. A browser without `:has()`
  shows the default node, `add`.
- The mosaic is a 48 by 34 pixel PNG, inlined as a data URI and scaled with
  `image-rendering: pixelated`. Copy it from the mock, or generate it at build time. It is always
  dark, in both themes, because it depicts the demo's own dark window.
- The outline is an illustration of the egui demo after three tasks are added. The ids, roles,
  labels, actions, and `data` keys come from `examples/demo_app`. The pane says that the client
  prints JSON. Keep that sentence.
- Every command in the third pane must be real syntax from the command-line client's source.

## Wordmark and mark

### Wordmark

The wordmark is the word `uipilot`, lower case, with square dots on its two letters `i`. The first
dot is a filled square in the text colour: the pixel. The second dot is an outlined square in the
trace colour: the node. The pixel sits over `ui`, and the node sits over `pilot`.

The letters are outlines of Atkinson Hyperlegible Next at weight 800 with -0.02em tracking, so the
wordmark doesn't depend on a font loading. This is the final artwork:

```html
<svg viewBox="0 0 297.8 94.2" role="img" aria-label="uipilot" xmlns="http://www.w3.org/2000/svg">
  <path fill="currentColor" d="M17.5 79.2Q10.8 79.2 6.95 76.75Q3.1 74.3 1.55 69.55Q0 64.8 0 57.9V28.4H16.5V53.8Q16.5 57.3 16.8 60.2Q17.1 63.1 18.55 64.85Q20 66.6 23.6 66.6Q28.2 66.6 29.95 63.8Q31.7 61 31.7 54.3V28.4H48.2V78H33.8L31.7 71Q29.5 74.7 26.3 76.95Q23.1 79.2 17.5 79.2ZM62 78V40.8H53.4V28.4H78.6V78ZM87 94.2V28.4H101.6L103.5 35Q105.2 32.2 107.75 30.45Q110.3 28.7 113.15 27.8Q116 26.9 118.4 26.9Q125 26.9 129.95 30.1Q134.9 33.3 137.65 39.2Q140.4 45.1 140.4 53.2Q140.4 61.3 137.65 67.15Q134.9 73 129.95 76.1Q125 79.2 118.4 79.2Q116 79.2 113.15 78.3Q110.3 77.4 107.75 75.55Q105.2 73.7 103.5 71V94.2ZM113.1 66.5Q117.2 66.5 120.3 63.15Q123.4 59.8 123.4 53.2Q123.4 46.7 120.3 43.1Q117.2 39.5 113.1 39.5Q109 39.5 105.85 42.45Q102.7 45.4 102.7 52.8Q102.7 60.2 105.85 63.35Q109 66.5 113.1 66.5ZM151.9 78V40.8H143.3V28.4H168.5V78ZM193.8 78Q187.5 78 183.7 76.9Q179.9 75.8 178.25 72.7Q176.6 69.6 176.6 63.5V7.2H193.2V58.3Q193.2 62.4 194.4 63.6Q195.6 64.8 199.8 64.8H204.5V78ZM234 79.2Q228.8 79.2 224 77.6Q219.2 76 215.4 72.75Q211.6 69.5 209.45 64.55Q207.3 59.6 207.3 52.9Q207.3 46.2 209.45 41.3Q211.6 36.4 215.4 33.2Q219.2 30 224 28.45Q228.8 26.9 234 26.9Q239.3 26.9 244.05 28.45Q248.8 30 252.6 33.2Q256.4 36.4 258.55 41.3Q260.7 46.2 260.7 52.9Q260.7 59.6 258.55 64.55Q256.4 69.5 252.6 72.75Q248.8 76 244.05 77.6Q239.3 79.2 234 79.2ZM234 66.6Q237 66.6 239.2 65.05Q241.4 63.5 242.65 60.45Q243.9 57.4 243.9 52.9Q243.9 48.3 242.6 45.35Q241.3 42.4 239.1 40.95Q236.9 39.5 234 39.5Q231.2 39.5 228.95 40.95Q226.7 42.4 225.4 45.35Q224.1 48.3 224.1 52.9Q224.1 57.4 225.35 60.45Q226.6 63.5 228.85 65.05Q231.1 66.6 234 66.6ZM287.8 78Q281.4 78 277.6 76.9Q273.8 75.8 272.15 72.75Q270.5 69.7 270.5 63.7V40.9H262.3V28.4H270.5V16H287V28.4H297.8V40.9H287V59.2Q287 62.6 288.45 63.65Q289.9 64.7 293.6 64.7H297.8V78Z"/>
  <rect fill="currentColor" x="60.8" y="0" width="19" height="19"/>
  <rect fill="none" stroke="var(--trace)" stroke-width="5.2" x="153.3" y="2.6" width="13.8" height="13.8"/>
</svg>
```

- The letters use `currentColor`. Set `color: var(--ink)` on the parent.
- The node uses `var(--trace)`. In a standalone file, write `#A80F5A` on a light ground or
  `#FF8CC0` on a dark ground.
- The view box is 297.8 by 94.2. The baseline is at y = 78, and the dots are 19 units square.
- Header size: `height: 1.8rem`. Minimum height: 20px. Below that, use the mark.
- Keep clear space of at least two dot widths (38 units) on every side.
- Inside a link, give the link `aria-label="uipilot home"` and the SVG `aria-hidden="true"`.
- Don't typeset the wordmark in live text, and don't redraw the dots as circles.

### Mark

The mark is the compact form: a pixel, a connector, and a node. Use it for the favicon and
wherever the wordmark doesn't fit.

```html
<svg viewBox="0 0 28 28" aria-hidden="true" focusable="false">
  <rect x="2" y="2" width="10" height="10" fill="currentColor"/>
  <path d="M7 12v9h8" fill="none" stroke="currentColor" stroke-width="2"/>
  <rect x="15.25" y="15.25" width="10.5" height="10.5" fill="none" stroke="var(--trace)" stroke-width="2.5"/>
</svg>
```

The favicon is the same drawing with fixed colours that follow the system theme. Save it as
`favicon.svg` in the site output:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28">
  <style>.p{fill:#0E2A2D}.l{stroke:#0E2A2D}.n{stroke:#A80F5A}@media (prefers-color-scheme:dark){.p{fill:#E6EFED}.l{stroke:#E6EFED}.n{stroke:#FF8CC0}}</style>
  <rect class="p" x="2" y="2" width="10" height="10"/>
  <path class="l" d="M7 12v9h8" fill="none" stroke-width="2"/>
  <rect class="n" x="15.25" y="15.25" width="10.5" height="10.5" fill="none" stroke-width="2.5"/>
</svg>
```

### Crate names

- **Lockup.** Where a crate name is a title, the family name is heavy and the member suffix is
  light: `<span class="lockup">uipilot<i>_egui</i></span>`. Weight carries the difference, not
  colour. Lockups appear in the family outline, in the two toolkit column titles on the home page,
  and as the two toolkit group titles in the docs sidebar.
- **Prose.** In running text, a crate or binary name is inline code: `uipilot_egui`,
  `uipilot-mcp`.
- **Brand.** Write "uipilot" in lower case everywhere, including at the start of a sentence. The
  domain `ui-pilot.dev` has a hyphen. The brand and the crates don't.

## Colour

The paper is a cool grey-green and the ink is a deep teal. The dark theme is a deep teal, not a
near-black, so both themes share one hue family. Links are teal, so that magenta keeps one meaning.

```css
:root {
  color-scheme: light dark;
  --paper: #EDF1F0;          /* page */
  --raised: #F8FAF9;         /* panels: inspector, family, notes */
  --sunk: #DFE6E4;           /* code blocks, inline code */
  --ink: #0E2A2D;            /* text, the trunk, frames */
  --ink-2: #3F5B5C;          /* secondary text */
  --rule: #A9BAB7;           /* decorative hairlines */
  --rule-strong: #6C8683;    /* borders that carry meaning, tree connectors */
  --trace: #A80F5A;          /* selected, current, focused */
  --trace-bg: #F7DCE9;       /* fill behind a selected row */
  --trace-on-shot: #FF8CC0;  /* rectangle drawn over the mosaic */
  --link: #0A5C66;
  --note: #0A5C66;
  --warn: #7A4A00;
  --tok-string: #1F5E2E;
  --tok-number: #0A5C66;
  --tok-comment: #4C6261;
}
@media (prefers-color-scheme: dark) {
  :root:not([data-theme="light"]) { /* the dark values below */ }
}
:root[data-theme="dark"] {
  --paper: #0E2529;
  --raised: #143035;
  --sunk: #0A1D20;
  --ink: #E6EFED;
  --ink-2: #A5BAB7;
  --rule: #34565A;
  --rule-strong: #6F908E;
  --trace: #FF8CC0;
  --trace-bg: #4A1F38;
  --trace-on-shot: #FF8CC0;
  --link: #7FD6DC;
  --note: #7FD6DC;
  --warn: #F0BE6A;
  --tok-string: #A6DBA0;
  --tok-number: #7FD6DC;
  --tok-comment: #8FA6A3;
}
:root[data-theme="light"] { color-scheme: light; }
:root[data-theme="dark"] { color-scheme: dark; }
```

The dark values appear twice in the stylesheet: once under the media query, and once under
`[data-theme="dark"]` for the theme button.

### Contrast

WCAG 2 contrast ratios, computed from the hex values.

| Foreground | Background | Light | Dark |
|---|---|---|---|
| `--ink` | `--paper` | 13.3 | 13.6 |
| `--ink` | `--raised` | 14.4 | 11.9 |
| `--ink` | `--sunk` | 11.9 | 14.8 |
| `--ink` | `--trace-bg` | 11.8 | 11.6 |
| `--ink-2` | `--paper` | 6.4 | 7.8 |
| `--ink-2` | `--raised` | 7.0 | 6.9 |
| `--ink-2` | `--sunk` | 5.8 | 8.5 |
| `--link` | `--paper` | 6.7 | 9.5 |
| `--link` | `--raised` | 7.3 | 8.3 |
| `--link` | `--sunk` | 6.1 | 10.4 |
| `--trace` | `--paper` | 6.4 | 7.4 |
| `--trace` | `--raised` | 7.0 | 6.5 |
| `--paper` | `--ink` (primary button) | 13.3 | 13.6 |
| `--paper` | `--trace` (primary button, hover) | 6.4 | 7.4 |
| `--note` | `--raised` | 7.3 | 8.3 |
| `--warn` | `--raised` | 7.1 | 8.2 |
| `--tok-string` | `--sunk` | 6.1 | 11.0 |
| `--tok-number` | `--sunk` | 6.1 | 10.4 |
| `--tok-comment` | `--sunk` | 5.1 | 6.7 |
| `--rule-strong` | `--paper` (not text) | 3.4 | 4.6 |
| `--rule-strong` | `--raised` (not text) | 3.7 | 4.0 |
| `--rule-strong` | `--sunk` (not text) | 3.1 | 5.0 |

- Every text pair is above 4.5. `--rule-strong` is above 3 on every surface.
- `--rule` is 1.8 on light paper and 2.0 on dark paper. Use it only for hairlines that carry no
  information, such as the lines between table rows. Never use it as the only edge of a control.
- Over the mosaic, the rectangle (`#FF8CC0` on `#1B1B1B`) is 8.0, and its tag text (`#16060E` on
  `#FF8CC0`) is 9.2.

## Type

One family in two cuts: Atkinson Hyperlegible Next for text and Atkinson Hyperlegible Mono for
code. The Braille Institute designed both for legibility and released them under the SIL Open
Font License 1.1. An accessibility typeface fits a library that reads apps through the
accessibility tree. Its slashed zero and its distinct `l`, `I`, and `1` help on pages full of ids.

| Role | npm package | Files to ship |
|---|---|---|
| Text, headings | `@fontsource-variable/atkinson-hyperlegible-next` | The `wght-normal` and `wght-italic` files of the `latin`, `latin-ext`, and `extra` subsets |
| Code, ids, role boxes | `@fontsource-variable/atkinson-hyperlegible-mono` | The `wght-normal` files of the `latin`, `latin-ext`, and `extra` subsets |

The mocks were made with version 6.0.0 of both packages. A file name has the form
`atkinson-hyperlegible-next-latin-wght-normal.woff2`. The two latin upright files are 33 kB and
17 kB. The italic is for emphasis in prose. Code is never italic, so the mono italic isn't
shipped.

The build copies the files from `node_modules` to `dist/fonts/` and writes its own `@font-face`
rules. Don't import the packages' CSS.

```css
@font-face {
  font-family: "Atkinson Hyperlegible Next";
  font-style: normal;
  font-weight: 200 800;
  font-display: swap;
  src: url("/fonts/atkinson-hyperlegible-next-latin-wght-normal.woff2") format("woff2");
  unicode-range: U+20-7E, U+A0-AC, U+AE-B4, U+B6-FF, U+131, U+152-153, U+2C6, U+2DA, U+2DC,
    U+300-301, U+303-304, U+308, U+2009, U+2013-2014, U+2018-201A, U+201C-201E, U+2022, U+2026,
    U+2039-203A, U+2044, U+20AC, U+2122, U+2212, U+2215;
}
/* Repeat for each file you ship. Copy each unicode-range from the package's wght.css or
   wght-italic.css, so that a browser fetches a subset only when a page uses it. */

:root {
  --font-sans: "Atkinson Hyperlegible Next", system-ui, -apple-system, "Segoe UI", Roboto,
    "Helvetica Neue", Arial, sans-serif;
  --font-mono: "Atkinson Hyperlegible Mono", ui-monospace, "SF Mono", "Cascadia Mono", Menlo,
    Consolas, "Liberation Mono", monospace;
}
```

Preload the two latin normal files on every page with `<link rel="preload" as="font"
type="font/woff2" crossorigin>`.

### Scale

The body is 17px (1.0625rem). The steps follow a ratio near 1.25.

| Use | Size | Weight | Line height | Tracking |
|---|---|---|---|---|
| Home `h1` | clamp(2.1rem, 4.7vw, 3.25rem) | 800 | 1.05 | -0.026em |
| Docs `h1` | clamp(2rem, 4vw, 2.6rem) | 800 | 1.15 | -0.022em |
| `h2` | 1.75rem on home, 1.55rem in docs | 750 | 1.15 | -0.012em |
| `h3` | 1.15rem | 750 | 1.15 | -0.012em |
| `h4` | 1rem | 700 | 1.15 | 0 |
| Lede | 1.25rem on home, 1.18rem in docs | 400 | 1.5 | 0 |
| Body | 1.0625rem | 400 | 1.6 | 0 |
| Navigation, tables, sidebar | 0.92rem to 0.95rem | 400 | 1.3 to 1.6 | 0 |
| Captions, small text | 0.8rem to 0.88rem | 400 | 1.3 to 1.45 | 0 |
| Code block | 0.875rem | 400 | 1.55 | 0 |
| Inline code | 0.9em | 400 | inherited | 0 |

Rules:

- Sentence case everywhere. No all-caps labels and no letter-spaced labels above headings.
- Text is left aligned. Paragraphs stop at 68ch. Headings use `text-wrap: balance`.
- The mono face is for code: code blocks, inline code, role boxes, node ids, and node values.
  Captions, labels, and step numbers use the text face.
- Emphasis weights are 650 (buttons, table heads, current page) and 700 (group titles, keywords).

## Spacing, shape, and lines

- **Spacing steps:** 0.25, 0.5, 0.75, 1, 1.5, 2, 3, and 4.5rem (`--s1` to `--s8`). Home sections
  are 4.5rem apart. A docs `h2` has 3rem above it. Blocks inside prose are 1.5rem apart.
- **Radius:** 0 for anything that depicts structure: panels, code blocks, tables, role boxes,
  rectangles, and the focus ring. 4px (`--radius-control`) for things you press: buttons, the
  theme button, and the copy button. Inline code has 2px.
- **Lines:** 1px. Use `--ink` for frames and the home trunk, `--rule-strong` for tree connectors,
  control outlines, and the docs trunk, and `--rule` for hairlines. Use 2px only for the trace,
  for the left edge of a code block, and under a table head.
- **No shadows, no gradients, no background textures.** Depth comes from `--paper`, `--raised`,
  and `--sunk`.
- **Trunk gutter:** 2.75rem on the home page, 2rem in docs, and 1.5rem or less under 720px.

## Layout

### Every page

1. A "Skip to content" link is the first focusable element.
2. The header holds the wordmark, the site navigation, the search field, and the theme button.
   The search field and the theme button are `hidden` in the HTML, and the script shows them.
3. `main` holds the page.
4. The footer holds one sentence and a row of links.

The header is sticky from 721px up. Under that width it scrolls with the page, and the
navigation wraps to a second row. There is no menu button.

Navigation labels and targets:

| Label | Target | Current when |
|---|---|---|
| Docs | `docs/index.md` | the page is the docs index or in the Guide group |
| egui | `docs/egui/quickstart.md` | the page is in the egui group |
| GPUI | `docs/gpui/quickstart.md` | the page is in the GPUI group |
| Reference | `docs/reference/commands.md` | the page is in the Reference group |
| GitHub | `https://github.com/methodify/uipilot` | never |

Mark the current link with `aria-current="true"`. It gets a 2px `--trace` underline.

### Home page

The page is one column, 70rem wide, drawn as an outline. `main` has the classes `wrap trunk`.
Each section is a `section.branch`. The first is `section.branch.root`.

| Order | Section | Content |
|---|---|---|
| 1 | Root (`h1`) | Headline, one lede paragraph, two buttons, then the inspector |
| 2 | Two toolkits, one protocol | One paragraph, then the crate family as an outline in a panel |
| 3 | Wire it into your app | Two columns, one per toolkit: lockup, one sentence, code, link to the quickstart |
| 4 | Drive it from anywhere | The command-line client with one command and its reply, the MCP server, in-process tests |
| 5 | How a command reaches your UI | One paragraph, then the three handlers as numbered steps |
| 6 | Off until you turn it on | A plain list of the safety defaults |
| 7 | If you are an agent | One paragraph, then `llms.txt`, `llms-full.txt`, and `docs/index.md` as an outline in a panel |
| 8 | Start | Three numbered steps, the limits note, two buttons |

Rules:

- The first screen at 1280 by 800 shows the headline, the lede, the buttons, and the top of the
  inspector. Don't put anything between the buttons and the inspector except its one-line
  introduction.
- The headline is "Drive your egui or GPUI app by its structure, not its pixels." It names both
  toolkits and states the idea. The whole headline is one weight and one colour.
- The home page says once that the crates were formerly `egui_agent` and `gpui_agent`: in the
  paragraph of section 2. Don't repeat it in the footer or in the limits note.
- The limits note in section 8 states: 0.5.0 is the first crates.io release. The test suites
  pass on Linux and Windows, and the `uipilot_gpui` tests, demo, and screenshots also pass on
  macOS (arm64). Two things are unverified on macOS: the default build-time Metal shader path,
  and `screenshot-capture` when Screen Recording permission is denied. GPUI screenshots work on
  Windows and macOS only, and `#[derive(Snapshot)]` serves `uipilot_egui` only.
- Section 5 describes both toolkits. Where the two differ, the sentence says "In egui" or "In GPUI".
- Code in the two columns of section 3 fits 55 characters a line, so that nothing is cut off at
  1280px.
- The two columns become one under 900px. The inspector's two panes stack under 860px.

### Docs shell

`body` has the class `doc`, which widens the page to 82rem so that the header lines up with the
sidebar.

```text
+------------------------------------------------------------------+
| wordmark                Docs  egui  GPUI  Reference  GitHub Theme |
+-------------+-----------------------------------+----------------+
| sidebar     | Docs / Guide                      | On this page   |
| (outline)   | # Page title                      | (outline)      |
| 14.5rem     | lede                              | 12rem          |
| sticky      | ## Section       fluid column     | sticky         |
|             | ...                               |                |
|             | previous / next                   |                |
|             | View as Markdown, Edit on GitHub  |                |
+-------------+-----------------------------------+----------------+
| footer                                                           |
+------------------------------------------------------------------+
```

| Width | Layout |
|---|---|
| 1181px and up | Sidebar, article, "On this page" |
| 821px to 1180px | Sidebar and article. "On this page" is hidden |
| 820px and under | Article, then the sidebar in a panel titled "All pages" |

- In the source, the article comes before the sidebar. Grid areas place the sidebar on the left.
  A keyboard or screen-reader user reaches the content first, and under 820px the sidebar falls
  below the article with no script.
- Under 820px, an "All pages" link at the top of the article jumps to the sidebar.
- The article is `main.prose`. It has a trunk on its left. The `h1` hangs from a filled square,
  and each `h2` hangs from an outlined square with a short tick. `h3` and `h4` have no marker.
- The article opens with breadcrumbs ("Docs / Guide"), the `h1` from the front matter `title`,
  and the front matter `description` as the lede.
- The article ends with a previous and next pager in sidebar order, then two links: "View this
  page as Markdown", to the raw `.md` copied next to the HTML, and "Edit this page on GitHub".
- "On this page" lists the `h2` headings only.

## Components

### The outline (`.ax`)

A nested list with connector lines in `--rule-strong`. A row holds some of these parts, in this
order:

| Part | Class | Treatment |
|---|---|---|
| Role | `.role` | Mono, 0.8rem, in a 1px box. For example `button`, `crate`, `binary` |
| Id | `.nid` | Mono, weight 650 |
| Label | none | Text face |
| Value | `.nval` | Mono, `--tok-number` |
| Actions | `.nact` | Mono, 0.8rem, `--ink-2`, pushed to the right |
| Description | `.ndesc` | Text face, `--ink-2` |

- **Selected row:** 2px `--trace` border on `--trace-bg`. Used for the selected node in the
  inspector and for the current page in the sidebar.
- **Hover on a row you can select:** 2px `--rule-strong` border. The row always reserves the
  2px, so nothing moves.
- Set `--row` to the height of the first line of a row, so that the connectors meet the text.

### Docs sidebar

The sidebar is the outline. The docs index is a bold link at the root. Each group title is a
node, and its pages are the children. The group titles are "Guide", the lockup `uipilot_egui`,
the lockup `uipilot_gpui`, and "Reference". The link text is each page's `title`. The current
page has `aria-current="page"` and the selected-row treatment.

### Code blocks

```html
<figure class="code">
  <figcaption><span>Shell</span><button type="button" hidden data-copy>Copy</button></figcaption>
  <pre tabindex="0" aria-label="Shell code" data-lang="console"><code>...</code></pre>
</figure>
```

- `--sunk` fill, 1px `--rule-strong` border, 2px `--ink` left edge, no radius.
- The caption is the text face at 0.8rem in `--ink-2`. It names the language in plain words:

  | Fence language | Caption |
  |---|---|
  | `console`, `sh`, `bash`, `shell` | Shell |
  | `rust` | Rust |
  | `toml` | TOML |
  | `json` | JSON |
  | `text`, or none | No caption bar |
  | anything else | The language name |

- Long lines scroll inside the block. The page never scrolls sideways. The `pre` has
  `tabindex="0"` so that a keyboard user can scroll it.
- The copy button is `hidden` in the HTML, and the script shows it. Without JavaScript there is
  no dead control.

### Syntax highlighting

Highlighting is weight first. Keywords are bold ink. Colour is for literals and comments only,
so that magenta never appears in code.

| Class | Tokens | Treatment |
|---|---|---|
| `.tok-kw` | Keywords, Rust attributes, TOML section heads | Weight 700, `--ink` |
| `.tok-str` | String literals | `--tok-string` |
| `.tok-num` | Numbers, `true`, `false`, `null` | `--tok-number` |
| `.tok-com` | Comments | `--tok-comment`, upright |
| `.tok-prompt` | The `$ ` prompt in a `console` block | `--ink-2`, `user-select: none` |

Everything else is ink: types, functions, punctuation, JSON keys, TOML keys, and command-line
flags. Highlight at build time with any highlighter, and map its token classes onto these five.
With highlight.js, for example: `hljs-keyword`, `hljs-meta`, and `hljs-section` map to `.tok-kw`;
`hljs-string` maps to `.tok-str`; `hljs-number` and `hljs-literal` map to `.tok-num`; and
`hljs-comment` maps to `.tok-com`. The stylesheet has no rule for any other token class.

### Command and reply

When a `console` fence is followed directly by a `json` fence, with nothing between them, the
JSON is the reply to the command. The build wraps the pair, and the reply hangs from the command
on an elbow connector, as a child node hangs from its parent.

```html
<div class="exchange">
  <figure class="code">...the console block...</figure>
  <figure class="code reply">...the json block, with the caption "Reply"...</figure>
</div>
```

- The reply is indented by 1.75rem (1.1rem under 820px).
- If any prose stands between the two fences, they stay two ordinary blocks.
- The raw markdown stays ordinary: a command, then its output.
- Show real output. If you shorten a reply, say so in the sentence before or after it.

### Inline code

Mono at 0.9em on `--sunk`, with padding of 0.08em by 0.3em and a 2px radius. It may break
anywhere in prose, and only at spaces inside a table cell. Inside a link it takes the link colour.

### Tables

```html
<div class="tablewrap" role="region" aria-label="Verbs" tabindex="0"><table>...</table></div>
```

- No vertical rules and no zebra stripes. The head row has a 2px `--ink` line under it. Rows have
  1px `--rule` lines, and the last row closes with `--rule-strong`.
- Cells are top aligned. Code in the first column doesn't wrap.
- The wrapper scrolls sideways when the table is wider than the column. The table's minimum
  width is 32rem. The wrapper is focusable so that a keyboard user can scroll it.
- For the `aria-label`, use the text of the nearest heading above the table.

### Notes and warnings

In markdown, a note is a blockquote that starts with a bold label: `> **Note:** ...` or
`> **Warning:** ...`. On GitHub and to a language model it reads as an ordinary quoted note.

- `**Note:**` becomes `<div class="note">`: `--raised` fill, 1px `--note` border with a 6px left
  edge, and the label in `--note`.
- `**Warning:**` becomes `<div class="note warn">`: the same shape in `--warn`.
- The label word carries the meaning. There are no icons, and magenta isn't used.
- Any other blockquote stays a quote: a 2px `--rule-strong` left line and `--ink-2` text.

### Numbered steps (`.steps`)

A number in a 1px square box, then a heading and its content. Use it only where the order
matters: the three handlers an action is offered to, and the three steps to start. The home page
uses it. In docs, an ordered list in markdown stays a plain numbered list.

### Buttons

| Kind | Rest | Hover |
|---|---|---|
| Primary (`.btn.primary`) | `--ink` fill, `--paper` text | `--trace` fill |
| Secondary (`.btn`) | 1px `--ink` outline, `--ink` text | `--sunk` fill |
| Theme and copy buttons | 1px `--rule-strong` outline, or none, small text | `--ink` outline |

The radius is 4px, and the label weight is 650. A label says what happens: "Read the docs",
"Source on GitHub", "Copy". Labels have no arrows and no icons. Use at most one primary button
in a group.

### Links

Links are `--link` with a 1px underline that thickens to 2px on hover. A link is never marked by
colour alone. Navigation links in the header, the sidebar, and "On this page" have no underline,
because their position marks them as links.

### Focus

```css
:focus-visible { outline: 2px solid var(--trace); outline-offset: 2px; border-radius: 0; }
```

Focus is the trace: a focused control looks like the selected node in the inspector. Every
interactive element shows it, including scrollable code blocks and table wrappers. Never remove
the outline.

### Headings

Each `h2` and `h3` in docs has an `id` and links to itself:
`<h2 id="verbs"><a class="anchor" href="#verbs">Verbs</a></h2>`. When the URL points at an `h2`,
its square turns magenta (`h2:target`): it is the selected node.

### Pager and page links

The pager is two bordered boxes with a small "Previous" or "Next" label over the page title. The
first page has no previous box, and the next box stays in the right column.

### Footer

A 1px `--ink` line, then one sentence ("uipilot is published by methodify under MIT OR
Apache-2.0.") and links: Docs, `llms.txt`, `llms-full.txt`, GitHub, crates.io.

### Motion

One transition: the inspector rectangle fades in over 120ms, under
`prefers-reduced-motion: no-preference`. Nothing animates on load or on scroll.

## What the build emits

`site/build.mjs` turns plain markdown into the structures above. The markdown needs no HTML and
no shortcodes.

| Markdown | Output |
|---|---|
| Front matter `title` | The `title` element ("Page title, uipilot" with a vertical bar in place of the comma), the `h1`, the sidebar link, the pager |
| Front matter `description` | `<meta name="description">`, and `<p class="lede">` under the `h1` |
| `## Heading`, `### Heading` | Heading with an `id` and a self link. `h2` headings feed "On this page" |
| Fenced code | `figure.code`, with the caption and token classes above |
| `console` fence, then `json` fence | `div.exchange` |
| Table | `div.tablewrap` around the table |
| `> **Note:**`, `> **Warning:**` | `div.note`, `div.note.warn` |
| A link that ends in `.md` | A link to the built page |

If the markdown body starts with an `h1` that repeats the title, the build drops it, so that the
page has one `h1`.

## Scripts

JavaScript is an enhancement. Every page reads and works without it. The script is one file,
`assets/site.js`, with no dependencies. Every page loads it with `defer`.

- **Theme.** `prefers-color-scheme` decides by default. The theme button is `hidden` in the HTML.
  The script shows it and labels it with the theme it switches to: "Dark theme" or "Light theme".
  A click sets `data-theme` on `<html>` and stores the choice in `localStorage` under
  `uipilot-theme`. A one-line script in `<head>` applies a stored choice before the first paint.
- **Copy.** The script shows each copy button. In a `console` block it copies the commands only:
  lines that start with `$ `, without the prompt, and their continuation lines. It leaves output
  out. The label changes to "Copied" for 1.5 seconds.
- **Search.** The search form is `hidden` in the HTML, and the script shows it. On first use the
  script fetches `search.json`, which the build writes with one entry for each `h2` or `h3`
  section, from the site's own origin. Results appear in a list under the field. The arrow keys
  move through them, Enter opens the first one, Escape closes the list, and `/` moves focus to
  the field.

## Do and don't

Do:

- Use magenta only for the trace: selected, current, targeted, focused, and the primary button's
  hover.
- Draw structure with the outline component. If something is a tree, show it as one.
- Keep square corners on structure and 4px corners on controls.
- State limits in plain words next to the feature they limit.
- Use real commands and real output. Check each one against the source.
- Write "uipilot" in lower case.

Don't:

- Don't add a second accent colour, and don't give egui and GPUI a colour each. The lockup tells
  them apart.
- Don't use magenta for links, notes, syntax, or decoration.
- Don't add shadows, gradients, rounded cards, icons, or illustrations.
- Don't set labels in capitals, and don't put a small label above a heading.
- Don't number things that aren't a sequence.
- Don't use the mono face for captions or labels that aren't code.
- Don't put an arrow in a link or a button.
- Don't use the inspector, or a copy of it, on a docs page.
- Don't load anything from another origin: no CDN scripts, no hosted fonts, no remote images.
- Don't animate anything on load or on scroll.

## Open points

- **Environment variables of the tools.** The pages pass `--socket`, `--pipe`, and `--token` on
  every command and name no environment variable. The tools read the endpoint and the token
  from three environment variables, and the rename doesn't say what the variables are called
  afterwards. When the names are final, add them to `docs/guide/cli.md` (the section
  "Reference: environment variables"), `docs/guide/mcp.md`, and `docs/guide/security.md`.
- **Version numbers.** The home page reads the release, egui, and GPUI versions from the
  `Cargo.toml` files. The mocks still show the wording they were approved with. The templates
  are right.
- **Replies on the home page.** The JSON reply in "Drive it from anywhere" is real output from
  the GPUI demo, captured with the binaries under their old names. The socket path in the
  command is translated to the new name. Capture it again after the rename.
- **Browsers.** The built pages were checked in headless Chrome at 1280px and 390px, in both
  themes. They weren't checked in Firefox or Safari.
