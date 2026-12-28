// Rain. Every drop falls, makes a ring on the water and is gone, and the rain goes on.

const sheet = document.getElementById("rain");
const pen = sheet.getContext("2d");
const isCalm = matchMedia("(prefers-reduced-motion: reduce)");
const LEAN = 0.07; // how far the wind pushes a drop while it falls

let wide = 0, high = 0, isSeen = false, isRunning = false, before = 0;
let drops = [], rings = [];

// The water begins above the lower edge. What falls far away is smaller, slower and paler.
const drop = (y) => {
  const near = Math.random();
  return { near, x: Math.random() * (wide + high * LEAN), y, speed: 0.42 + near * 0.55, long: 14 + near * 30, floor: high - 74 + near * 62 };
};

function fill() {
  const many = Math.round(Math.min(150, wide / 9));
  drops = Array.from({ length: many }, () => drop(Math.random() * high));
  rings = [];
}

function draw() {
  pen.clearRect(0, 0, wide, high);
  pen.lineCap = "round";
  for (const d of drops) {
    pen.strokeStyle = `rgb(168 203 233 / ${0.1 + d.near * 0.34})`;
    pen.lineWidth = 0.7 + d.near * 0.9;
    pen.beginPath();
    pen.moveTo(d.x, d.y);
    pen.lineTo(d.x + d.long * LEAN, d.y - d.long);
    pen.stroke();
  }
  for (const r of rings) {
    pen.strokeStyle = `rgb(168 203 233 / ${(1 - r.age) * (0.15 + r.near * 0.45)})`;
    pen.lineWidth = 1;
    pen.beginPath();
    pen.ellipse(r.x, r.y, 2 + r.age * (9 + r.near * 24), 0.6 + r.age * (2 + r.near * 6), 0, 0, 7);
    pen.stroke();
  }
}

function step(now) {
  if (!isSeen || isCalm.matches) return void (isRunning = false);
  const passed = Math.min(50, now - before);
  before = now;
  drops = drops.map((d) => {
    d.y += d.speed * passed;
    d.x -= d.speed * passed * LEAN;
    if (d.y < d.floor) return d;
    rings.push({ x: d.x, y: d.floor, near: d.near, age: 0 });
    return drop(-Math.random() * high * 0.4);
  });
  for (const r of rings) r.age += passed / 900;
  rings = rings.filter((r) => r.age < 1);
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
