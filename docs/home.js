// Actors that send each other messages. One that is clicked crashes, and is started again.

const field = document.getElementById("field");
const pen = field.getContext("2d");
const isCalm = matchMedia("(prefers-reduced-motion: reduce)");
const GREEN = "#7fb089", LIGHT = "#d5efda", RED = "#ee9a88", LINE = "#29352d";
const COUNT = 46, NEAR = 0.2, DOWN = 900, FLIGHT = 700;

let wide = 0, high = 0, isSeen = false, before = 0;
let messages = [];

// Places from 0 to 1, always the same, and none too close to another.
let seed = 7;
const chance = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const actors = [];
for (let tries = 0; actors.length < COUNT && tries < 5000; tries++) {
  const a = { x: 0.05 + chance() * 0.9, y: 0.08 + chance() * 0.84, size: 4 + chance() * 4, turn: chance() * 6.3, crashed: -1e9, lit: -1e9 };
  if (actors.every((b) => Math.hypot(a.x - b.x, a.y - b.y) > 0.1)) actors.push(a);
}
for (const a of actors) a.near = actors.filter((b) => b !== a && Math.hypot(a.x - b.x, a.y - b.y) < NEAR);

const isDown = (a, now) => now - a.crashed < DOWN;
const at = (a, now) => {
  const sway = isCalm.matches ? 0 : 5;
  return [a.x * wide + Math.sin(now / 1900 + a.turn) * sway, a.y * high + Math.cos(now / 2300 + a.turn) * sway];
};

function draw(now) {
  pen.clearRect(0, 0, wide, high);
  pen.strokeStyle = LINE;
  pen.lineWidth = 1;
  pen.beginPath();
  for (const a of actors) for (const b of a.near) {
    if (a.x > b.x || isDown(a, now) || isDown(b, now)) continue;
    pen.moveTo(...at(a, now));
    pen.lineTo(...at(b, now));
  }
  pen.stroke();

  pen.fillStyle = LIGHT;
  for (const m of messages) {
    const part = (now - m.sent) / FLIGHT;
    const [x, y] = at(m.from, now), [toX, toY] = at(m.to, now);
    dot(x + (toX - x) * part, y + (toY - y) * part, 2.4);
  }

  for (const a of actors) {
    const [x, y] = at(a, now);
    const gone = now - a.crashed;
    if (gone < DOWN) {
      // Its place stays, with a ring that gets wider.
      pen.strokeStyle = RED;
      pen.globalAlpha = 1 - gone / DOWN;
      pen.beginPath();
      pen.arc(x, y, a.size + (gone / DOWN) * 30, 0, 7);
      pen.stroke();
      pen.globalAlpha = 1;
      continue;
    }
    const grown = Math.min(1, (gone - DOWN) / 250);
    pen.fillStyle = now - a.lit < 220 || gone < DOWN + 500 ? LIGHT : GREEN;
    dot(x, y, a.size * grown);
  }
}

function dot(x, y, size) {
  pen.beginPath();
  pen.arc(x, y, size, 0, 7);
  pen.fill();
}

function step(now) {
  if (!isSeen) return;
  if (!isCalm.matches && now - before > 90) {
    before = now;
    const from = actors[Math.floor(Math.random() * actors.length)];
    const to = from.near[Math.floor(Math.random() * from.near.length)];
    if (to && !isDown(from, now) && !isDown(to, now)) messages.push({ from, to, sent: now });
  }
  messages = messages.filter((m) => {
    if (isDown(m.to, now)) return false;
    if (now - m.sent < FLIGHT) return true;
    m.to.lit = now;
    return false;
  });
  draw(now);
  requestAnimationFrame(step);
}

function crash(a) {
  if (!isDown(a, performance.now())) a.crashed = performance.now();
}

field.onclick = (e) => {
  const now = performance.now();
  const far = (a) => {
    const [x, y] = at(a, now);
    return Math.hypot(x - e.offsetX, y - e.offsetY);
  };
  crash(actors.reduce((best, a) => (far(a) < far(best) ? a : best)));
};
document.getElementById("crash").onclick = () => crash(actors[Math.floor(Math.random() * actors.length)]);

new ResizeObserver(() => {
  const sharp = devicePixelRatio || 1;
  wide = field.clientWidth;
  high = field.clientHeight;
  field.width = wide * sharp;
  field.height = high * sharp;
  pen.setTransform(sharp, 0, 0, sharp, 0, 0);
  draw(performance.now());
}).observe(field);

// Nothing is drawn while nobody looks.
new IntersectionObserver(([entry]) => {
  const was = isSeen;
  isSeen = entry.isIntersecting;
  if (isSeen && !was) requestAnimationFrame(step);
}).observe(field);
