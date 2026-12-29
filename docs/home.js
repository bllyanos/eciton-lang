// Ants push blocks through the evening. Now and then one of them falls, another one runs up and takes
// its place, and the block never stops.

const sheet = document.getElementById("ants");
const pen = sheet.getContext("2d");
const isCalm = matchMedia("(prefers-reduced-motion: reduce)");

// Far away everything is smaller, slower and paler. `up` is how high the ground is.
const LANES = [
  { size: 0.55, up: 168, tint: "#86594a" },
  { size: 0.9, up: 124, tint: "#4a3433" },
  { size: 1.45, up: 62, tint: "#0e1419" },
];
const SPEED = 0.03; // of the ants in front, in pixels per millisecond
const BODY = 35; // how much room an ant needs
const STUD = 15; // how wide a block is for each of its studs
const REACH = 7; // how far a foot goes to the front and to the back
const EVERY = 1700; // so often one of them falls

let wide = 0, high = 0, isSeen = false, isRunning = false, before = 0, next = 0;
let lanes = [];

const some = (from, to) => from + Math.random() * (to - from);
const one = (list) => list[Math.floor(Math.random() * list.length)];

// A team is a block and those behind it. `late` is how far an ant still has to run.
function team(at) {
  const studs = one([2, 3, 4, 4, 6]);
  const many = Math.max(2, Math.min(4, studs - (Math.random() < 0.5)));
  const ants = Array.from({ length: many }, () => ({ late: 0, pace: some(0, 6) }));
  return { at, studs, tall: Math.random() < 0.3 ? 2 : 1, ants, rides: Math.random() < 0.25 };
}

function fill() {
  lanes = LANES.map((lane) => {
    const teams = [];
    let at = 0;
    while (at * lane.size < wide + 260) {
      const t = team(0);
      at += t.ants.length * BODY;
      t.at = at;
      at += t.studs * STUD + some(20, 80);
      teams.push(t);
    }
    return { ...lane, teams, round: at, gone: some(0, at), fallen: [] };
  });
}

// Where the back of a block is. Whoever leaves on the right comes again from the left.
const place = (lane, t) => ((t.at + lane.gone) % lane.round) - 130;

function oval(x, y, rx, ry, turn = 0) {
  pen.beginPath();
  pen.ellipse(x, y, rx, ry, turn, 0, 7);
  pen.fill();
}

function line(...points) {
  pen.beginPath();
  points.forEach(([x, y], i) => (i ? pen.lineTo(x, y) : pen.moveTo(x, y)));
  pen.stroke();
}

// Its head is at x, and its feet are on the ground, which is at 0. `way` is how far it has come.
function ant(x, way, isPushing) {
  const lean = isPushing ? 1.6 : 0;
  pen.lineWidth = 1.2;
  // Three feet stand while the other three move, as with real ones.
  for (let i = 0; i < 6; i++) {
    const turn = (((way / (REACH * 4) + (((i % 3) + (i > 2)) % 2) / 2) % 1) + 1) % 1;
    // On the ground a foot stays where it is, and the ant moves on. Then it swings to the front.
    const isDown = turn < 0.5;
    const step = isDown ? REACH - turn * 4 * REACH : -REACH + (turn - 0.5) * 4 * REACH;
    const lift = isDown ? 0 : Math.sin((turn - 0.5) * 2 * Math.PI) * 3;
    const leg = i % 3;
    const hip = x - 11.5 - leg * 2.6;
    const foot = hip + [9, -1, -12][leg] + step * 0.75;
    const knee = hip + [6, foot > hip ? 2 : -2, -7][leg] + step * 0.3;
    line([hip, -10], [knee, -13.5 - lift * 0.6], [foot, -lift]);
  }
  oval(x - 24.5, -11.5 + lean, 7, 4.4, 0.16);
  oval(x - 14, -10.4, 4.6, 2.4, -0.08);
  oval(x - 6, -11.8 - lean, 4.2, 3.4, 0.25);
  pen.lineWidth = 1.1;
  const nod = Math.sin(way / 9) * 1.2;
  line([x - 4, -14 - lean], [x - 2, -19.5 - lean], [x + (isPushing ? 0 : 3.5), -21 - lean + nod]);
}

function block(x, y, studs, tall) {
  const w = studs * STUD - 1;
  for (let i = 0; i < tall; i++) {
    const top = y - (i + 1) * 17;
    pen.fillRect(x, top, w, i ? 16 : 17.5);
    for (let s = 0; s < studs; s++) pen.fillRect(x + s * STUD + 3, top - 3.5, STUD - 7, 4);
  }
}

function draw() {
  pen.clearRect(0, 0, wide, high);
  pen.lineCap = pen.lineJoin = "round";
  for (const lane of lanes) {
    pen.fillStyle = pen.strokeStyle = lane.tint;
    pen.fillRect(0, high - lane.up, wide, lane.up);
    pen.save();
    pen.translate(0, high - lane.up + 0.5);
    pen.scale(lane.size, lane.size);
    for (const t of lane.teams) {
      const x = place(lane, t);
      block(x, 0, t.studs, t.tall);
      if (t.rides) {
        pen.save();
        pen.translate(0, -17 * t.tall - 3.5);
        ant(x + t.studs * STUD * 0.5 + 15, 3, false);
        pen.restore();
      }
      t.ants.forEach((a, i) => {
        pen.globalAlpha = Math.min(1, (190 - a.late) / 50);
        ant(x - i * BODY - a.late, lane.gone - a.late + a.pace, !i && !a.late);
      });
      pen.globalAlpha = 1;
    }
    for (const f of lane.fallen) {
      // On its back, with the legs in the air.
      const turn = Math.min(1, f.age * 6);
      pen.save();
      pen.globalAlpha = Math.min(1, (1 - f.age) * 2.5);
      pen.translate(f.x, -11 * turn);
      pen.scale(1, 1 - 2 * turn || 0.01);
      pen.translate(0, 5 * turn);
      ant(0, f.way, false);
      pen.restore();
    }
    pen.restore();
  }
}

// One of a team that somebody can see. The others move up, and a new one comes from behind.
function fall() {
  const lane = one(lanes);
  const seen = lane.teams.filter((t) => {
    const x = place(lane, t) * lane.size;
    return x > wide * 0.12 && x < wide * 0.92 && t.ants.every((a) => !a.late);
  });
  if (!seen.length) return;
  const t = one(seen);
  const i = t.ants.length - 1;
  const [lost] = t.ants.splice(i, 1);
  lane.fallen.push({ x: place(lane, t) - i * BODY, way: lane.gone + lost.pace, age: 0 });
  t.ants.push({ late: 190, pace: some(0, 6) });
}

function step(now) {
  if (!isSeen || isCalm.matches) return void (isRunning = false);
  const passed = Math.min(50, now - before);
  before = now;
  for (const lane of lanes) {
    lane.gone += SPEED * passed;
    for (const t of lane.teams) for (const a of t.ants) a.late = Math.max(0, a.late - SPEED * 1.6 * passed);
    for (const f of lane.fallen) f.age += passed / 5000;
    lane.fallen = lane.fallen.filter((f) => f.age < 1);
  }
  next -= passed;
  if (next < 0) {
    next = EVERY;
    fall();
  }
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
  if (wide !== was) fill();
  draw();
}).observe(sheet);

// Nothing moves while nobody looks.
new IntersectionObserver(([entry]) => {
  isSeen = entry.isIntersecting;
  start();
}).observe(sheet);
isCalm.addEventListener("change", start);
