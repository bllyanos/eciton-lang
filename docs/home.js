// Ants, seen from above. They wander about as they like, and some of them push blocks. Now and then one of
// those falls. The nearest one takes its place, and the block moves on.

const sheet = document.getElementById("ants");
const pen = sheet.getContext("2d");
const isCalm = matchMedia("(prefers-reduced-motion: reduce)");

const STUD = 17; // how wide a block is for each of its studs
const REACH = 4.5; // how far a foot goes to the front and to the back
const EVERY = 2600; // so often one of them falls

let wide = 0, high = 0, isSeen = false, isRunning = false, before = 0, next = 1500;
let ants = [], blocks = [], fallen = [], words = [];
let middle = []; // around all words but the last ones, for what is large

const some = (from, to) => from + Math.random() * (to - from);
const one = (list) => list[Math.floor(Math.random() * list.length)];
// The shorter way from one direction to another.
const between = (a, b) => Math.atan2(Math.sin(b - a), Math.cos(b - a));
const toward = (o, turn, most) => (o.turn += Math.max(-most, Math.min(most, between(o.turn, turn))));

const newAnt = (x, y) => ({ x, y, turn: some(-3, 3), bend: 0, size: some(0.8, 1.1), pace: some(0.04, 0.065), way: some(0, 20), rest: 0, block: null, slot: 0, holds: false });

// It moves to where its longer side looks, and they push from behind.
function newBlock(x, y) {
  const studs = one([2, 3, 4, 4, 6]);
  return { x, y, turn: some(-3, 3), bend: 0, studs, slots: studs > 4 ? 5 : studs, far: Math.hypot(studs, 2) * STUD * 0.5 };
}

function slot(b, i, behind = 0) {
  const side = ((i + 0.5) / b.slots - 0.5) * b.studs * STUD;
  const back = -STUD - 12 - behind;
  const [c, s] = [Math.cos(b.turn), Math.sin(b.turn)];
  return [b.x + back * c - side * s, b.y + back * s + side * c];
}

const isIn = (r, x, y, room) => x > r.left - room && x < r.right + room && y > r.top - room && y < r.bottom + room;

function spot(room) {
  for (let i = 0; i < 60; i++) {
    const [x, y] = [some(0, wide), some(0, high)];
    if (![...words, ...(room > 40 ? middle : [])].some((r) => isIn(r, x, y, room)) && !blocks.some((b) => Math.hypot(b.x - x, b.y - y) < b.far + room)) return [x, y];
  }
  return [some(0, wide), high - 40];
}

function fill() {
  const room = wide * high;
  blocks = [];
  fallen = [];
  const many = Math.max(3, Math.min(9, Math.round(room / 120000)));
  for (let i = 0; i < many; i++) blocks.push(newBlock(...spot(60)));
  ants = Array.from({ length: Math.max(24, Math.min(80, Math.round(room / 13000))) }, () => newAnt(...spot(16)));
  for (const b of blocks) for (let i = 0; i < b.slots; i++) take(b, i);
  for (const a of ants) if (a.block) hold(a);
}

// The nearest one that has nothing to do comes to help.
function take(b, i) {
  let best = null, least = Infinity;
  for (const a of ants) {
    const far = Math.hypot(a.x - b.x, a.y - b.y);
    if (!a.block && far < least) [best, least] = [a, far];
  }
  if (best) Object.assign(best, { block: b, slot: i, holds: false, rest: 0 });
}

function hold(a) {
  [a.x, a.y] = slot(a.block, a.slot);
  a.turn = a.block.turn;
  a.holds = true;
}

// Turns away from the words on the page, which somebody wants to read.
function leaveWords(o, rects, ahead, room, most) {
  const [x, y] = [o.x + Math.cos(o.turn) * ahead, o.y + Math.sin(o.turn) * ahead];
  const r = rects.find((r) => isIn(r, x, y, room) || isIn(r, o.x, o.y, room));
  if (!r) return false;
  const [w, h] = [(r.right - r.left) / 2, (r.bottom - r.top) / 2];
  const [dx, dy] = [(o.x - r.left - w) / w, (o.y - r.top - h) / h];
  toward(o, Math.abs(dx) > Math.abs(dy) ? (dx > 0 ? 0 : Math.PI) : dy > 0 ? Math.PI / 2 : -Math.PI / 2, most);
  return true;
}

function moveBlock(b, passed) {
  const holding = ants.filter((a) => a.block === b && a.holds).length;
  const speed = (0.024 * holding) / b.slots;
  b.bend = Math.max(-1, Math.min(1, b.bend + some(-0.05, 0.05)));
  if (!leaveWords(b, middle, 70, b.far + 8, 0.0014 * passed)) {
    const near = blocks.find((o) => o !== b && Math.hypot(o.x - b.x, o.y - b.y) < o.far + b.far + 60);
    if (near) toward(b, Math.atan2(b.y - near.y, b.x - near.x), 0.0005 * passed);
    else b.turn += b.bend * 0.00025 * passed;
  }
  b.x += Math.cos(b.turn) * speed * passed;
  b.y += Math.sin(b.turn) * speed * passed;
  // Whoever leaves the page comes back on the other side, with those who push.
  const out = b.far + 50;
  const dx = b.x < -out ? wide + 2 * out : b.x > wide + out ? -wide - 2 * out : 0;
  const dy = b.y < -out ? high + 2 * out : b.y > high + out ? -high - 2 * out : 0;
  b.x += dx;
  b.y += dy;
  for (const a of ants) if (a.block === b && a.holds) {
    a.way += speed * passed;
    hold(a);
  }
}

function moveAnt(a, passed) {
  let speed = a.pace;
  if (a.block) {
    // First to a place behind the block, and then up to it.
    const [sx, sy] = slot(a.block, a.slot);
    const side = Math.hypot(a.x - sx, a.y - sy);
    const front = (a.x - a.block.x) * Math.cos(a.block.turn) + (a.y - a.block.y) * Math.sin(a.block.turn) > -STUD - 6;
    const [x, y] = side < 34 && !front ? [sx, sy] : slot(a.block, a.slot, front ? 60 : 24);
    if (side < 4) return hold(a);
    speed = side < 34 ? 0.05 : 0.1;
    toward(a, Math.atan2(y - a.y, x - a.x), 0.007 * passed);
  } else if (a.rest > 0) {
    a.rest -= passed;
    a.turn += some(-0.004, 0.004) * passed;
    return;
  } else {
    if (Math.random() < 0.00025 * passed) a.rest = some(200, 1100);
    if (Math.random() < 0.0006 * passed) a.bend = some(-1, 1) * 2.4;
    a.bend = Math.max(-2.6, Math.min(2.6, a.bend + some(-0.35, 0.35)));
    if (!leaveWords(a, words, 26, 12, 0.006 * passed)) {
      const near = blocks.find((b) => Math.hypot(b.x - a.x, b.y - a.y) < b.far + 24);
      if (near) toward(a, Math.atan2(a.y - near.y, a.x - near.x), 0.005 * passed);
      else a.turn += a.bend * 0.0011 * passed;
    }
  }
  a.x += Math.cos(a.turn) * speed * passed;
  a.y += Math.sin(a.turn) * speed * passed;
  a.way += speed * passed;
  if (a.block) return;
  a.x = a.x < -20 ? wide + 20 : a.x > wide + 20 ? -20 : a.x;
  a.y = a.y < -20 ? high + 20 : a.y > high + 20 ? -20 : a.y;
}

function oval(x, y, rx, ry) {
  pen.beginPath();
  pen.ellipse(x, y, rx, ry, 0, 0, 7);
  pen.fill();
}

function line(...points) {
  pen.beginPath();
  points.forEach(([x, y], i) => (i ? pen.lineTo(x, y) : pen.moveTo(x, y)));
  pen.stroke();
}

// It looks to the right. `curl` is 1 when it lies on its back, with the legs drawn in.
function drawAnt(a, curl = 0) {
  pen.save();
  pen.translate(a.x, a.y);
  pen.rotate(a.turn);
  pen.scale(a.size, a.size);
  pen.lineWidth = 1.25;
  for (const side of [-1, 1]) for (let leg = 0; leg < 3; leg++) {
    // Three feet stand while the other three move, as with real ones.
    const turn = (a.way / (REACH * 4) + ((leg + (side > 0)) % 2) / 2) % 1;
    const step = (turn < 0.5 ? REACH - turn * 4 * REACH : -REACH + (turn - 0.5) * 4 * REACH) * (1 - curl);
    const at = 1 - curl * 0.55;
    const hip = 2.2 - leg * 2.2;
    line([hip, side * 1.5], [[6, 0, -5.5][leg] * at + step * 0.4, side * [6.5, 7.5, 7][leg] * at], [[10, 0.5, -11][leg] * at * (1 - curl * 0.6) + step, side * [10, 12.5, 12][leg] * at * (1 - curl * 0.45)]);
  }
  oval(-9, 0, 6.6, 4.5);
  oval(0, 0, 4.2, 2.4);
  oval(7, 0, 3.5, 3.3);
  pen.lineWidth = 0.95;
  const feel = Math.sin(a.way / 5) * 1.3;
  line([9.3, -1.6], [12.5, -4], [16.5, -4.6 + feel]);
  line([9.3, 1.6], [12.5, 4], [16.5, 4.6 + feel]);
  pen.restore();
}

function drawBlock(b, ink, light) {
  pen.save();
  pen.translate(b.x, b.y);
  pen.rotate(b.turn);
  pen.fillStyle = ink;
  pen.beginPath();
  pen.roundRect(-STUD, (-b.studs * STUD) / 2, 2 * STUD, b.studs * STUD, 2.5);
  pen.fill();
  pen.strokeStyle = light;
  pen.lineWidth = 1.3;
  for (let i = 0; i < b.studs; i++) for (const x of [-0.5, 0.5]) {
    pen.beginPath();
    pen.arc(x * STUD, (i + 0.5 - b.studs / 2) * STUD, STUD * 0.3, 0, 7);
    pen.stroke();
  }
  pen.restore();
}

const isBehind = (b) => words.some((r) => isIn(r, b.x, b.y, b.far * 0.7));

function draw() {
  const look = getComputedStyle(sheet);
  const [ink, light] = [look.color, look.outlineColor];
  pen.clearRect(0, 0, wide, high);
  pen.lineCap = pen.lineJoin = "round";
  pen.fillStyle = pen.strokeStyle = ink;
  for (const f of fallen) {
    pen.globalAlpha = Math.min(1, (1 - f.age) * 2.5);
    drawAnt(f, Math.min(1, f.age * 8));
  }
  for (const a of ants) {
    // One that has to cross the words is hardly there.
    pen.globalAlpha = words.some((r) => isIn(r, a.x, a.y, 4)) || (a.holds && isBehind(a.block)) ? 0.14 : 1;
    drawAnt(a);
  }
  for (const b of blocks) {
    pen.globalAlpha = isBehind(b) ? 0.14 : 1;
    drawBlock(b, ink, light);
  }
  pen.globalAlpha = 1;
}

function fall() {
  const seen = ants.filter((a) => a.holds && a.x > 30 && a.x < wide - 30 && a.y > 30 && a.y < high - 30);
  if (!seen.length) return;
  const a = one(seen);
  ants = ants.filter((o) => o !== a);
  fallen.push({ ...a, turn: a.turn + some(-0.8, 0.8), age: 0 });
  take(a.block, a.slot);
  // Another one starts at the edge.
  ants.push(Math.random() < 0.5 ? newAnt(one([-18, wide + 18]), some(0, high)) : newAnt(some(0, wide), one([-18, high + 18])));
}

function move(passed) {
  for (const b of blocks) moveBlock(b, passed);
  for (const a of ants) if (!a.holds) moveAnt(a, passed);
  for (const f of fallen) f.age += passed / 6000;
  fallen = fallen.filter((f) => f.age < 1);
  next -= passed;
  if (next > 0) return;
  next = EVERY;
  fall();
}

function step(now) {
  if (!isSeen || isCalm.matches) return void (isRunning = false);
  move(Math.min(50, now - before));
  before = now;
  draw();
  requestAnimationFrame(step);
}

function start() {
  if (isRunning || !isSeen || isCalm.matches) return;
  isRunning = true;
  before = performance.now();
  requestAnimationFrame(step);
}

new ResizeObserver(() => {
  const sharp = Math.min(2, devicePixelRatio || 1);
  const was = wide;
  wide = sheet.clientWidth;
  high = sheet.clientHeight;
  sheet.width = wide * sharp;
  sheet.height = high * sharp;
  pen.setTransform(sharp, 0, 0, sharp, 0, 0);
  const home = sheet.getBoundingClientRect();
  words = [...sheet.parentElement.querySelectorAll("h1, p")].map((e) => {
    // Only as wide as what is written there.
    const inside = document.createRange();
    inside.selectNodeContents(e);
    const r = inside.getBoundingClientRect();
    return { left: r.left - home.left, right: r.right - home.left, top: r.top - home.top, bottom: r.bottom - home.top };
  });
  const all = words.slice(0, -1);
  const most = (side, of) => of(...all.map((r) => r[side]));
  middle = [{ left: most("left", Math.min), right: most("right", Math.max), top: most("top", Math.min), bottom: most("bottom", Math.max) }];
  if (wide !== was) fill();
  draw();
}).observe(sheet);

// Nothing moves while nobody looks.
new IntersectionObserver(([entry]) => {
  isSeen = entry.isIntersecting;
  start();
}).observe(sheet);
isCalm.addEventListener("change", start);
// The colours are other ones at night.
new MutationObserver(draw).observe(document.documentElement, { attributes: true });
