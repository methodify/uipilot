// The home page inspector: the egui task-list demo (examples/demo_app) after three tasks are
// added, as a pixel mosaic beside the snapshot outline. See "Signature element" in DESIGN.md.
//
// The outline is an illustration, not a captured run. Its ids, roles, labels, actions, and
// `data` keys come from examples/demo_app. Every command is real syntax of the command-line
// client: check each one against the client's source (cli.rs) when you change it.

// assets/mosaic.png is 48 by 34 pixels. BOX gives each node's cells in it: x0, y0, x1, y1.
const W = 48;
const H = 34;
const BOX = {
  new_task: [2, 8, 31, 11],
  add: [32, 8, 39, 11],
  show_done: [2, 13, 15, 15],
  clear_done: [2, 17, 15, 20],
  task_0: [2, 24, 24, 26],
  task_1: [2, 27, 17, 29],
  task_2: [2, 30, 27, 32],
};

const SOCK = '/tmp/uipilot_egui_demo.sock';
const cli = (rest) => `uipilot --socket ${SOCK} ${rest}`;

// id, role, label, value, actions, command, sentence
const NODES = [
  ['new_task', 'text_input', null, '"ship it"', ['set_value'],
    cli(`set-value '{"id":"new_task"}' '"ship it"'`),
    "Set the field's text."],
  ['add', 'button', 'Add', null, ['click'],
    cli(`invoke click --target '{"id":"add"}'`),
    'Click the button by its id.'],
  ['show_done', 'checkbox', 'Show done', 'true', ['click', 'set_value'],
    cli(`set-value '{"id":"show_done"}' 'false'`),
    'Set the toggle to a known state.'],
  ['clear_done', 'button', 'Clear done', null, ['click'],
    cli('invoke clear_done'),
    "Call the app's own verb. It runs the method that the button calls."],
  ['task_0', 'checkbox', 'Read the snapshot', 'true', ['click', 'set_value'],
    cli(`query '{"id":"task_0"}'`),
    'Read one node without taking a full snapshot.'],
  ['task_1', 'checkbox', 'Click by id', 'false', ['click', 'set_value'],
    cli(`invoke click --target '{"id":"task_1"}'`),
    'Tick the task.'],
  ['task_2', 'checkbox', 'Wait for a predicate', 'false', ['click', 'set_value'],
    cli(`wait-for '{"value_eq":{"target":{"id":"task_2"},"value":true}}' --timeout 3000`),
    'Block until the task is done, or fail after three seconds.'],
  ['task_count', 'value', null, '3', [],
    cli(`query '{"id":"task_count"}'`),
    'Read a piece of app state that is never drawn.'],
];
const DEFAULT = 'add';

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function rects() {
  return Object.entries(BOX).map(([id, [x0, y0, x1, y1]]) => {
    const role = NODES.find((n) => n[0] === id)[1];
    const pct = (v) => v.toFixed(2);
    const style = `left:${pct((x0 - 0.5) / W * 100)}%;top:${pct((y0 - 0.5) / H * 100)}%;`
      + `width:${pct((x1 - x0 + 1) / W * 100)}%;height:${pct((y1 - y0 + 1) / H * 100)}%`;
    return `<div class="rect r-${id}" style="${style}" aria-hidden="true"><span>${role} ${id}</span></div>`;
  }).join('\n');
}

function tree() {
  const rows = NODES.map(([id, role, label, value, actions]) => {
    const parts = [`<span class="role">${role}</span>`, `<span class="nid">${id}</span>`];
    if (label) parts.push(`<span>${esc(label)}</span>`);
    if (value !== null) parts.push(`<span class="nval">${esc(value)}</span>`);
    if (actions.length) parts.push(`<span class="nact">${actions.join(' ')}</span>`);
    const checked = id === DEFAULT ? ' checked' : '';
    return `<li><input type="radio" name="node" id="n-${id}"${checked}><label class="row" for="n-${id}">${parts.join('')}</label></li>`;
  }).join('\n');
  return `<ul class="ax">
<li><div class="row"><span class="nid">snapshot</span></div>
<ul>
<li><div class="row"><span class="nid">nodes</span></div>
<ul>
${rows}
</ul>
</li>
<li><div class="row"><span class="nid">data</span></div>
<ul>
<li><div class="row"><span class="nid">tasks</span><span class="ndesc">3 items, each with text and done</span></div></li>
<li><div class="row"><span class="nid">total_added</span><span class="nval">3</span></div></li>
</ul>
</li>
</ul>
</li>
</ul>`;
}

// `renderCode(lang, source, options)` is the build's code-block renderer.
function details(renderCode) {
  return NODES.map(([id, , , , , cmd, sentence]) =>
    `<div class="detail d-${id}"><p>${esc(sentence)}</p>\n${renderCode('console', `$ ${cmd}`, { bare: true })}\n</div>`,
  ).join('\n');
}

// One pair of rules per node: :has() shows the rectangle and the command of the checked radio.
// A browser without :has() shows the default node.
function css() {
  const r = [];
  for (const [id] of NODES) {
    r.push(`.inspect:has(#n-${id}:checked) .r-${id},.inspect:has(label[for=n-${id}]:hover) .r-${id}{opacity:1}`);
    r.push(`.inspect:has(#n-${id}:checked) .d-${id}{display:block}`);
  }
  r.push('.inspect:has(#n-task_count:checked) .nopixels{display:block}');
  r.push(`@supports not selector(:has(*)){.r-${DEFAULT}{opacity:1}.d-${DEFAULT}{display:block}}`);
  return r.join('\n');
}

export default { rects, tree, details, css };
