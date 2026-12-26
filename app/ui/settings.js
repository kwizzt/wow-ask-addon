'use strict';
const { event: { listen }, core: { invoke } } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const nice = (word) => word[0].toUpperCase() + word.slice(1);
let now = {}, claude = 'checking', capturing = false;

/* ---- the shortcut's keys: Windows numbers and the words for them ---- */
const NAMES = { Space: [0x20, 'Space'], Tab: [0x09, 'Tab'], Enter: [0x0D, 'Enter'], Insert: [0x2D, 'Insert'], Home: [0x24, 'Home'],
  End: [0x23, 'End'], PageUp: [0x21, 'Page Up'], PageDown: [0x22, 'Page Down'], Backquote: [0xC0, '`'] };
for (let i = 0; i < 26; i++) NAMES['Key' + String.fromCharCode(65 + i)] = [65 + i, String.fromCharCode(65 + i)];
for (let i = 0; i < 10; i++) { NAMES['Digit' + i] = [0x30 + i, String(i)]; NAMES['Numpad' + i] = [0x60 + i, 'Num ' + i]; }
for (let i = 1; i <= 24; i++) NAMES['F' + i] = [0x6F + i, 'F' + i];
function keysName([held, key]) {
  const word = Object.values(NAMES).find(([number]) => number === key);
  return [held & 2 && 'Ctrl', held & 1 && 'Alt', held & 4 && 'Shift', word ? word[1] : 'key ' + key].filter(Boolean).join('+');
}

/* ---- drawing ---- */
function bar(id, values) {
  for (const value of values) {
    const b = document.createElement('button');
    b.textContent = nice(value);
    b.dataset.value = value;
    b.setAttribute('role', 'radio');
    b.addEventListener('click', () => choose(id, value));
    $(id).append(b);
  }
  $(id).addEventListener('keydown', (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step) return;
    const at = values.indexOf(now[id]) + step;
    if (values[at]) choose(id, values[at]).then(() => $(id).children[at].focus());
  });
}
bar('model', ['haiku', 'sonnet', 'opus']);
bar('effort', ['low', 'medium', 'high', 'xhigh', 'max']);

function note(id, words, bad) {
  $(id).textContent = words;
  $(id).classList.toggle('bad-text', !!bad);
}
function row(name, mark, words, action, main) {
  $(name + '-mark').className = mark;
  note(name + '-note', words);
  const b = $(name + '-go');
  b.hidden = !action;
  b.textContent = action || '';
  b.className = main ? 'go' : '';
  b.disabled = false;
}
function drawClaude(problem) {
  const looks = {
    checking: ['busy', 'Checking...'],
    missing: ['bad', problem || "Claude Code isn't installed. It's made by Anthropic and takes a few minutes.", 'Install', true],
    'signed out': ['bad', problem || 'Sign in with the account that has your Claude plan.', 'Sign in', true],
    ready: [problem ? 'bad' : 'good', problem || 'Signed in, using your plan', 'Test'],
    installing: ['busy', 'Installing Claude Code. This can take a few minutes.'],
    signing: ['busy', 'Finish signing in with your browser.'],
    testing: ['busy', 'Asking Claude...'],
    works: ['good', 'Works. Claude answered.', 'Test'],
  };
  row('claude', ...looks[claude]);
}
function drawAddon() {
  const a = now.addon;
  if (!a.installed && !a.problem) return row('addon', 'busy', 'Looking for WoW...');
  if (a.problem) return row('addon', 'bad', a.problem, 'Choose folder', true);
  const then = { restart: 'Installed. Restart WoW, then set your key under Options > Keybindings > Ask Claude.',
    reload: 'Updated. Type /reload in WoW to use it.' }[a.then];
  row('addon', 'good', then || 'Installed and up to date', 'Change folder');
}
async function draw() {
  now = await invoke('status');
  $('version').textContent = now.version;
  for (const id of ['model', 'effort']) {
    for (const b of $(id).children) {
      const on = b.dataset.value === now[id];
      b.setAttribute('aria-checked', on);
      b.tabIndex = on ? 0 : -1;
    }
  }
  drawAddon();
  $('paused').checked = now.paused;
  $('startup').checked = now.startup;
  $('spot').hidden = !now.moved;
  if (!capturing) {
    $('keys').textContent = keysName(now.keys);
    note('keys-note', now.shortcutTaken ? 'Another program uses these keys. Pick others.' : 'Shows or hides the popup', now.shortcutTaken);
  }
  $('update').hidden = !now.update;
  if (now.update) {
    $('update-name').textContent = `Version ${now.update.version} is ready`;
    if (!now.updating && !$('update').dataset.problem) $('update-notes').textContent = now.update.notes;
  }
}
async function choose(what, value) {
  let problem = '';
  try { await invoke('choose', { what, value }); } catch (e) { problem = String(e); }
  await draw();
  return problem;
}

/* ---- Claude ---- */
async function checkClaude() {
  claude = await invoke('claude_state');
  drawClaude();
}
$('claude-go').addEventListener('click', async () => {
  const [busy, command] = { missing: ['installing', 'install_claude'], 'signed out': ['signing', 'sign_in'] }[claude] || ['testing', 'test_claude'];
  claude = busy;
  drawClaude();
  let problem = '';
  try { await invoke(command); } catch (e) { problem = String(e); }
  claude = await invoke('claude_state');
  if (busy === 'testing' && !problem) claude = 'works';
  drawClaude(problem);
});

/* ---- the rest ---- */
$('addon-go').addEventListener('click', () => invoke('choose_wow'));
$('try').addEventListener('click', () => invoke('try_popup'));
$('spot').addEventListener('click', () => choose('spot', null));
for (const id of ['paused', 'startup']) $(id).addEventListener('change', () => choose(id, $(id).checked));

$('keys').addEventListener('click', () => {
  if (capturing) return;
  capturing = true;
  invoke('choose', { what: 'keys', value: null });
  $('keys').textContent = 'Press keys...';
  note('keys-note', 'Hold Ctrl or Alt and press another key. Esc keeps the old ones.');
});
async function capture(e) {
  if (!capturing) return;
  e.preventDefault();
  e.stopPropagation();
  if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return;
  const key = NAMES[e.code];
  let value = [(e.ctrlKey ? 2 : 0) | (e.altKey ? 1 : 0) | (e.shiftKey ? 4 : 0), key ? key[0] : 0];
  if (e.key === 'Escape') value = now.keys;
  capturing = false;
  const problem = await choose('keys', value);
  if (problem) note('keys-note', problem, true);
}
addEventListener('keydown', capture, true);
addEventListener('blur', () => {          // clicking away keeps the old keys
  if (!capturing) return;
  capturing = false;
  choose('keys', now.keys);
});

$('install-update').addEventListener('click', async () => {
  const b = $('install-update');
  b.disabled = true;
  delete $('update').dataset.problem;
  $('update-notes').textContent = 'Downloading. Ask Claude closes and opens again by itself.';
  try { await invoke('install_update'); } catch (e) {
    $('update').dataset.problem = 'yes';
    $('update-notes').textContent = String(e);
    b.disabled = false;
    b.textContent = 'Try again';
  }
});
$('check').addEventListener('click', async () => {
  note('check-note', 'Checking...');
  try {
    await invoke('check_update');
    await draw();
    note('check-note', now.update ? '' : 'You have the newest version.');
  } catch (e) { note('check-note', "Couldn't reach GitHub. Try again later.", true); }
});
listen('status', draw);
addEventListener('contextmenu', (e) => e.preventDefault());
draw();
drawClaude();
checkClaude();
