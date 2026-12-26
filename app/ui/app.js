'use strict';
const { event: { listen }, core: { invoke } } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const panel = $('panel'), scroll = $('scroll'), turns = $('turns'), text = $('text'), bar = $('bar'), title = $('title');
const still = matchMedia('(prefers-reduced-motion: reduce)');
const TOP = 16, BOTTOM = 28;               // space around the panel for its shadow
const FADE = 180, GROW = 300, LINGER = 20000;

let room = 560, open = false, used = false, busy = false, over = false;
let turn = null;                           // the question being answered
let first = null, stick = true;            // where the visible part starts; whether to keep it in place
let fadeTimer, hideTimer, shrinkTimer, windowHeight = 0;

/* ---- size: the window follows the panel, so the game stays clickable around it ---- */
function setWindow(height) {
  if (height === windowHeight) return;
  windowHeight = height;
  invoke('resize', { height });
}
function fit() {
  const fixed = panel.offsetHeight - scroll.offsetHeight;
  const above = first ? first.offsetTop : 0; // older questions stay out of sight: scroll up for them
  const least = menuOpen() ? $('menu').offsetTop + $('menu').offsetHeight + 12 : 0;
  const height = Math.min(Math.max(Math.ceil(fixed + turns.offsetHeight - above), least), room);
  const needed = height + TOP + BOTTOM;
  clearTimeout(shrinkTimer);
  if (needed > windowHeight) setWindow(Math.ceil(needed / 80) * 80);      // grow ahead, in steps
  shrinkTimer = setTimeout(() => setWindow(needed), GROW + 60);           // then match exactly
  panel.style.height = height + 'px';
  scroll.classList.toggle('long', height === room);  // only then is there something to scroll to
}

/* ---- showing and hiding ---- */
function show({ summoned, empty }) {
  clearTimeout(fadeTimer);
  if (!open) {
    open = true;
    used = false;
    fit();
    requestAnimationFrame(() => requestAnimationFrame(() => panel.classList.add('open')));
  }
  text.placeholder = empty ? 'Ask a question' : 'Ask a follow-up';
  if (summoned) {
    use();
    setTimeout(() => text.focus(), 30);
  } else {
    linger();
  }
}
function hide() {
  if (!open) return;
  open = over = false;                     // no mouseleave comes once the window is gone
  stopCounting();
  openMenu(false);
  panel.classList.remove('open');
  text.blur();
  invoke('closing');
  fadeTimer = setTimeout(() => invoke('faded'), still.matches ? 0 : FADE);
}
function use() {
  used = true;
  stopCounting();
}
function stopCounting() {
  clearTimeout(hideTimer);
  bar.classList.remove('counting');
}
function linger() {                        // an answer nobody touches goes away by itself
  stopCounting();
  if (!open || used || busy || over) return;
  void bar.offsetWidth;                    // restart the animation
  bar.classList.add('counting');
  hideTimer = setTimeout(hide, LINGER);
}

/* ---- model and effort ---- */
const CHOICES = { model: ['haiku', 'sonnet', 'opus'], effort: ['low', 'medium', 'high', 'xhigh', 'max'] };
let picked = { model: 'sonnet', effort: 'medium' }, answeredWith = null; // what is chosen now, and what the last question used
const nice = (word) => word[0].toUpperCase() + word.slice(1);
const both = (p) => nice(p.model) + ', ' + p.effort;

function menuOpen() { return !$('menu').inert; }
function openMenu(on) {
  if (on === menuOpen()) return;
  $('menu').inert = !on;
  $('pick').setAttribute('aria-expanded', on);
  if (open) fit();
}
function drawPick() {
  $('pick-name').textContent = both(picked);
  for (const id in CHOICES) {
    for (const b of $(id).children) {
      const on = b.dataset.value === picked[id];
      b.setAttribute('aria-checked', on);
      b.tabIndex = on ? 0 : -1;
    }
  }
  const changed = answeredWith && both(answeredWith) !== both(picked);
  $('menu-note').textContent = !answeredWith ? 'Used for your next question'
    : changed ? 'Used from your next question on' : (busy ? 'This question uses ' : 'This answer used ') + both(answeredWith);
  $('again').hidden = !changed || busy;
}
async function pick(what, value) {
  picked[what] = value;
  drawPick();
  try { await invoke('choose', { what, value }); } catch { /* the next look at the settings puts it right */ }
}
async function readPick() {
  const s = await invoke('status');
  if (s) picked = { model: s.model, effort: s.effort };
  drawPick();
}
for (const id in CHOICES) {
  for (const value of CHOICES[id]) {
    const b = add('button', '', nice(value), $(id));
    b.type = 'button';
    b.dataset.value = value;
    b.setAttribute('role', 'radio');
    b.addEventListener('click', () => pick(id, value));
  }
  $(id).addEventListener('keydown', (e) => {
    const at = CHOICES[id].indexOf(picked[id]) + ({ ArrowRight: 1, ArrowLeft: -1 }[e.key] || 0);
    if (CHOICES[id][at] && CHOICES[id][at] !== picked[id]) { pick(id, CHOICES[id][at]); $(id).children[at].focus(); }
  });
}
$('pick').addEventListener('click', () => openMenu(!menuOpen()));
$('again').addEventListener('click', () => { openMenu(false); invoke('again'); });

/* ---- messages ---- */
function add(tag, className, words, parent) {
  const made = document.createElement(tag);
  made.className = className;
  if (words !== undefined) made.textContent = words;
  parent.append(made);
  return made;
}
/* A question from the game shows from its top. A follow-up keeps its end in view. */
function place() {
  if (!stick) return;
  const followUp = first !== turns.lastElementChild;
  scroll.scrollTop = followUp ? scroll.scrollHeight : first ? first.offsetTop + 1 : 0;
}
new ResizeObserver(place).observe(scroll);
scroll.addEventListener('wheel', () => { stick = false; }, { passive: true });
scroll.addEventListener('pointerdown', (e) => { if (e.offsetX > scroll.clientWidth) stick = false; });

function setBusy(on, words) {
  busy = on;
  panel.classList.toggle('busy', on);
  title.textContent = words || (on ? 'Thinking' : 'Ask Claude');
  panel.classList.remove('notice');
  drawPick();
}
function question({ text: asked, item, fresh, again, model, effort }) {
  if (turn) {                              // the next one can start before the last has finished flowing
    turn.shown = turn.full.length;
    draw(turn);
  }
  if (again && turns.lastElementChild) {   // the new answer takes the old one's place
    if (first === turns.lastElementChild) first = null;
    turns.lastElementChild.remove();
  }
  if (model) answeredWith = { model, effort };
  const box = add('section', 'turn', undefined, turns);
  if (item) {
    const head = add('div', item.quest ? 'item quest' : 'item', undefined, box);
    add('b', '', item.name, head);
    if (item.note) add('span', '', item.note, head);
  }
  const usual = item && (item.quest ? /^(\[[^\]]*\] )?What (do I do next for|is) this quest, and /.test(asked) : /upgrade/i.test(asked));
  if (!usual) {                            // the heading says enough for the questions the key asks
    add('div', 'asked', item ? asked.replace(/^\[[^\]]*\]\s*/, '') : asked, box);
  }
  turn = { box, rows: [], words: add('div', 'text', undefined, box), full: '', shown: 0, done: false, failed: false };
  while (turns.children.length > 30) turns.firstChild.remove();
  if (fresh || !first || !first.isConnected) first = box;
  stick = true;
  setBusy(true);
  stopCounting();
  fit();
  place();
}

const KINDS = ['UPGRADE', 'SIDEGRADE', 'SKIP', 'KEEP'];
/* "VERDICT | set | KIND | reason", but also without the first word or with the middle two swapped. */
function verdict(line) {
  const parts = line.split('|').map((p) => p.trim());
  if (/^\W*PART$/i.test(parts[0]) && parts.length > 2) return { set: parts[1], reason: parts.slice(2).join(' | ') };
  if (/^\W*VERDICT\W*$/i.test(parts[0])) parts.shift();
  if (parts.length < 3) return null;
  const kinds = parts.slice(0, 2).map((p) => KINDS.indexOf(p.replace(/\W/g, '').toUpperCase()));
  const at = kinds[1] >= 0 ? 1 : 0;
  if (kinds[at] < 0) return null;
  return { set: parts[1 - at], kind: KINDS[kinds[at]], reason: parts.slice(2).join(' | ') };
}
/* A verdict line still being written waits until it can be shown properly. */
function unfinished(line) {
  const start = line.replace(/^\W+/, '');
  return line.includes('|') || (start && ['VERDICT', 'PART', ...KINDS].some((word) => word.startsWith(start.trim())));
}
const MARKS = { UPGRADE: '\u2191 Upgrade', SIDEGRADE: '\u2194 Sidegrade', SKIP: '\u2715 Skip', KEEP: '\u2713 In use' };

function draw(t) {
  const lines = t.full.slice(0, t.shown).split('\n'), rest = [];
  let row = 0;
  for (const line of lines) {
    const m = verdict(line);
    if (m) {
      if (!t.rows[row]) {
        const box = add('div', m.kind ? 'verdict' : 'verdict part', undefined, t.box);
        const name = add('div', '', m.set, box);
        if (m.kind) add('i', m.kind, MARKS[m.kind], name);
        t.rows[row] = add('div', '', '', box);
        t.box.append(t.words);
      }
      t.rows[row++].textContent = m.reason;
    } else if (t.done || !unfinished(line)) {
      rest.push(line);
    }
  }
  t.words.textContent = rest.join('\n').trim();
  t.words.classList.toggle('failed', t.failed);
}

/* Text arrives in bursts: let it out at an even pace. */
let flowing = false;
function flow() {
  const t = turn;
  if (!t) { flowing = false; return; }
  const left = t.full.length - t.shown;
  if (left > 0) {
    t.shown += still.matches || document.hidden ? left : Math.max(2, Math.ceil(left / 14));
    draw(t);
    fit();
    place();
  }
  if (t.shown < t.full.length) { requestAnimationFrame(flow); return; }
  flowing = false;
  if (t.done) {
    draw(t);
    fit();
    turn = null;
    setBusy(false);
    text.placeholder = 'Ask a follow-up';
    linger();
  }
}
function write(words, done, failed) {
  if (!turn) return;
  if (!words.startsWith(turn.full.slice(0, turn.shown))) turn.shown = 0;   // it started over
  Object.assign(turn, { full: words, done, failed });
  if (!done) title.textContent = 'Answering';
  if (!flowing) { flowing = true; document.hidden ? flow() : requestAnimationFrame(flow); }
}

/* ---- what the app says ---- */
listen('room', (e) => { room = e.payload; });
listen('show', (e) => show(e.payload));
listen('hide', hide);
listen('question', (e) => question(e.payload));
listen('searching', () => { if (turn) { turn.full = ''; title.textContent = 'Searching'; } });
listen('partial', (e) => write(e.payload, false, false));
listen('answer', (e) => write(e.payload.text, true, e.payload.failed));
listen('newer', (e) => { $('newer').hidden = !e.payload; });
listen('notice', (e) => {
  title.textContent = e.payload;
  panel.classList.add('notice');           // makes room for the longer words
  setTimeout(() => {
    if (title.textContent !== e.payload) return;
    title.textContent = busy ? 'Thinking' : 'Ask Claude';
    panel.classList.remove('notice');
  }, 5000);
});

listen('status', readPick);
readPick();

/* ---- what you do ---- */
$('ask').addEventListener('submit', async (e) => {
  e.preventDefault();
  const words = text.value.trim();
  if (!words || busy) return;
  use();
  openMenu(false);
  if (await invoke('typed', { text: words })) text.value = '';
});
$('close').addEventListener('click', hide);
$('newer').addEventListener('click', () => { invoke('settings'); hide(); });
$('new').addEventListener('click', () => {
  invoke('new_chat');
  turn = first = null;
  turns.replaceChildren();
  answeredWith = null;
  openMenu(false);
  setBusy(false);
  text.placeholder = 'Ask a question';
  use();
  fit();
  text.focus();
});
panel.addEventListener('pointerdown', (e) => {
  if (e.target.closest('#close, #newer')) return;
  if (!used || !document.hasFocus()) invoke('engage');
  use();
  if (!e.target.closest('#menu, #pick')) openMenu(false);
});
panel.addEventListener('mouseenter', () => { over = true; stopCounting(); });
panel.addEventListener('mouseleave', () => { over = false; linger(); });
addEventListener('keydown', (e) => { if (e.key === 'Escape') menuOpen() ? openMenu(false) : hide(); });
addEventListener('contextmenu', (e) => e.preventDefault());
