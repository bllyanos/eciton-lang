// The shapes of the front page: a word, a number, a tree, a cluster. They are solid and stand still. What crashes breaks into
// pieces, and new ones take their places. Only the browser does this, and no server.
"use strict";
(() => {
  const isCalm = matchMedia("(prefers-reduced-motion: reduce)");
  const places = [...document.querySelectorAll(".stage")];
  if (!places.length) return;

  // ---- what is shown. Each one draws on a canvas, in the color that it has already.
  const counted = { value: 5 };
  const lives = [1, 1, 1];
  const nodes = [{ rooms: ["lobby", "garden"], is_up: true }, { rooms: ["kitchen", "library"], is_up: true }, { rooms: ["attic", "cellar"], is_up: true }];
  const FACE = '900 200px "Archivo", sans-serif';

  function letters(pen, w, h, text, most) {
    pen.font = FACE;
    pen.textBaseline = "alphabetic";
    const size = pen.measureText(text);
    const wide = size.actualBoundingBoxLeft + size.actualBoundingBoxRight, high = size.actualBoundingBoxAscent + size.actualBoundingBoxDescent;
    let sx = w / wide, sy = h / high;
    if (sx > sy * most) sx = sy * most;
    if (sy > sx * 1.35) sy = sx * 1.35;
    pen.save();
    pen.translate((w - wide * sx) / 2 + size.actualBoundingBoxLeft * sx, (h - high * sy) / 2 + size.actualBoundingBoxAscent * sy);
    pen.scale(sx, sy);
    pen.fillText(text, 0, 0);
    pen.restore();
  }

  function ring(pen, x, y, r, thick) {
    pen.lineWidth = thick;
    pen.beginPath();
    pen.arc(x, y, r, 0, 7);
    pen.stroke();
  }

  function road(pen, ax, ay, bx, by, from, to, thick) {
    const far = Math.hypot(bx - ax, by - ay), ux = (bx - ax) / far, uy = (by - ay) / far;
    pen.lineWidth = thick;
    pen.beginPath();
    pen.moveTo(ax + ux * from, ay + uy * from);
    pen.lineTo(bx - ux * to, by - uy * to);
    pen.stroke();
  }

  // Where the circles are, in parts of the place. The labels in the page stand at the same places.
  const TREE = [[0.5, 0.2], [0.17, 0.76], [0.5, 0.76], [0.83, 0.76]];
  const CLUSTER = [[0.5, 0.23], [0.2, 0.76], [0.8, 0.76]];
  const radius = (w, h, part) => Math.min(w, h) * part;

  const shapes = {
    word: (pen, w, h) => letters(pen, w, h, "ECITON", 1.35),
    count: (pen, w, h) => letters(pen, w, h, String(counted.value), 1.05),
    tree: (pen, w, h) => {
      const r = radius(w, h, 0.125);
      TREE.forEach(([x, y], n) => {
        ring(pen, x * w, y * h, r, r * 0.42);
        if (n) road(pen, TREE[0][0] * w, TREE[0][1] * h, x * w, y * h, r * 1.3, r * 1.3, r * 0.2);
      });
    },
    cluster: (pen, w, h) => {
      const r = radius(w, h, 0.17);
      CLUSTER.forEach(([x, y], n) => {
        if (!nodes[n].is_up) return;
        ring(pen, x * w, y * h, r, r * 0.3);
        CLUSTER.slice(n + 1).forEach(([x2, y2], m) => {
          if (nodes[n + 1 + m].is_up) road(pen, x * w, y * h, x2 * w, y2 * h, r * 1.2, r * 1.2, r * 0.18);
        });
      });
    },
    mark: (pen, w, h) => {
      const size = Math.min(w, h) / 62;
      pen.save();
      pen.translate((w - 64 * size) / 2, (h - 62 * size) / 2);
      pen.scale(size, size);
      pen.lineCap = pen.lineJoin = "round";
      pen.fill(new Path2D("M24.8 19.1A22 22 0 0 0 39.2 19.1A11.5 11.5 0 0 1 54.4 31.3A34 34 0 0 1 49.7 45.2A9 9 0 0 1 42 49.5H22A9 9 0 0 1 14.3 45.2A34 34 0 0 1 9.6 31.3A11.5 11.5 0 0 1 24.8 19.1Z"));
      const jaws = new Path2D("M20 44A15 15 0 0 0 28 60A15 15 0 0 1 25 46ZM44 44A15 15 0 0 1 36 60A15 15 0 0 0 39 46Z");
      pen.lineWidth = 3; pen.fill(jaws); pen.stroke(jaws);
      pen.lineWidth = 6; pen.stroke(new Path2D("M28.5 25L18.5 5L4 12.5M35.5 25L45.5 5L60 12.5"));
      pen.restore();
    },
  };

  // The number of the circle that a point belongs to, which is the nearest one.
  function circle(shape, px, py, w, h) {
    const centers = shape === "tree" ? TREE : shape === "cluster" ? CLUSTER : [];
    const r = radius(w, h, shape === "tree" ? 0.18 : 0.22);
    const far = centers.map(([cx, cy]) => Math.hypot(px - cx * w, py - cy * h)), least = Math.min(...far);
    return least < r ? far.indexOf(least) : -1;
  }

  // ---- a stage cuts its shape into squares. At rest they touch, and nobody sees them.
  const AROUND = 110; // pixels around a stage, for what flies off
  const HOME = 0, FALLS = 1, COMES = 2;
  const random = (from, to) => from + Math.random() * (to - from);
  const stages = new Map();

  function open(place) {
    const sheet = document.createElement("canvas");
    sheet.setAttribute("aria-hidden", "true");
    place.prepend(sheet);
    const stage = { place, sheet, pen: sheet.getContext("2d"), pieces: [], leaving: [], picture: null, isShown: false, isRunning: false, before: 0 };
    stages.set(place, stage);
    return stage;
  }

  // Draws the shape, and lists the squares that have something in them.
  function cut(stage) {
    const sharp = Math.min(2, devicePixelRatio || 1), w = stage.place.clientWidth, h = stage.place.clientHeight;
    const unit = Math.round((innerWidth < 700 ? 13 : 22) * sharp);
    const picture = document.createElement("canvas");
    picture.width = Math.round((w + 2 * AROUND) * sharp); picture.height = Math.round((h + 2 * AROUND) * sharp);
    const pen = picture.getContext("2d", { willReadFrequently: true });
    pen.scale(sharp, sharp);
    pen.translate(AROUND, AROUND);
    pen.fillStyle = pen.strokeStyle = getComputedStyle(document.body).getPropertyValue("--shape").trim();
    shapes[stage.place.dataset.shape](pen, w, h);
    const data = pen.getImageData(0, 0, picture.width, picture.height).data, pieces = [];
    for (let y = 0; y < picture.height; y += unit) for (let x = 0; x < picture.width; x += unit) {
      let sum = 0;
      for (let qy = y; qy < Math.min(y + unit, picture.height); qy++) for (let qx = x; qx < Math.min(x + unit, picture.width); qx++) sum = (sum * 31 + data[(qy * picture.width + qx) * 4 + 3]) % 1000000007;
      if (!sum) continue;
      const left = (x + unit / 2) / sharp - AROUND, above = (y + unit / 2) / sharp - AROUND;
      pieces.push({ x, y, unit, sum, picture, left, above, group: circle(stage.place.dataset.shape, left, above, w, h), state: HOME, dx: 0, dy: 0, angle: 0, size: 1, seen: 1, wait: 0, age: 0 });
    }
    return { picture, pieces, sharp };
  }

  const falls = (piece, wait) => Object.assign(piece, { state: FALLS, wait, vx: random(-150, 150), vy: random(-260, -20), turn: random(-5, 5) });
  const comes = (piece, from, wait) => Object.assign(piece, { state: COMES, wait, age: 0, fromX: from[0] - piece.left, fromY: from[1] - piece.above, fromAngle: random(-1.6, 1.6), seen: 0 });

  // Shows what the shape is now. Squares that look as before stay where they are.
  function form(stage, isSudden) {
    const { picture, pieces, sharp } = cut(stage);
    const old = new Map(stage.pieces.map((p) => [p.x + ":" + p.y, p]));
    stage.picture = picture; stage.sharp = sharp;
    if (stage.sheet.width !== picture.width || stage.sheet.height !== picture.height) { stage.sheet.width = picture.width; stage.sheet.height = picture.height; }
    if (isSudden || isCalm.matches) stage.leaving = [];
    else {
      for (const p of pieces) {
        const was = old.get(p.x + ":" + p.y);
        if (was && was.sum === p.sum && was.state === HOME) { old.delete(p.x + ":" + p.y); continue; }
        comes(p, [p.left + random(-50, 50), p.above + random(40, 100)], 0.12 + random(0, 0.22) + Math.max(0, p.left) / stage.place.clientWidth * (stage.isShown ? 0.1 : 0.6));
      }
      for (const p of old.values()) if (p.state === HOME || p.state === COMES) stage.leaving.push(falls(p, 0));
    }
    stage.pieces = pieces;
    stage.isShown = true;
    run(stage);
  }

  // ---- crashes. New pieces come from `from`, or from where the old ones were.
  function crash(stage, which, from, pause) {
    let count = 0;
    for (const p of stage.pieces) {
      if (p.state !== HOME || !which(p)) continue;
      count++;
      if (isCalm.matches) continue;
      stage.leaving.push(falls({ ...p }, 0));
      comes(p, from || [p.left + random(-30, 30), p.above + random(-70, -20)], pause + random(0, 0.3));
    }
    run(stage);
    return count;
  }

  // ---- time. A stage draws only while something moves in it.
  function run(stage) {
    if (isCalm.matches) return draw(stage);
    if (stage.isRunning) return;
    stage.isRunning = true;
    stage.before = performance.now();
    requestAnimationFrame((now) => step(stage, now));
  }

  function step(stage, now) {
    const passed = Math.min(0.05, Math.max(0, now - stage.before) / 1000);
    stage.before = now;
    for (const p of stage.leaving) {
      p.vy += 1100 * passed;
      p.dx += p.vx * passed; p.dy += p.vy * passed;
      p.angle += p.turn * passed;
      p.seen -= passed * 1.7;
    }
    stage.leaving = stage.leaving.filter((p) => p.seen > 0);
    let moving = stage.leaving.length;
    for (const p of stage.pieces) {
      if (p.state !== COMES) continue;
      moving++;
      if (p.wait > 0) { p.wait -= passed; continue; }
      p.age = Math.min(1, p.age + passed / 0.55);
      const left = (1 - p.age) ** 3;
      p.dx = p.fromX * left; p.dy = p.fromY * left; p.angle = p.fromAngle * left; p.size = 1 - 0.6 * left; p.seen = Math.min(1, p.age * 4);
      if (p.age === 1) p.state = HOME;
    }
    draw(stage);
    if (moving) requestAnimationFrame((next) => step(stage, next)); else stage.isRunning = false;
  }

  function draw(stage) {
    const { pen, sheet, sharp } = stage;
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.globalAlpha = 1;
    pen.clearRect(0, 0, sheet.width, sheet.height);
    if (stage.pieces.every((p) => p.state === HOME)) pen.drawImage(stage.picture, 0, 0);
    else for (const p of stage.pieces) if (p.state === HOME) pen.drawImage(p.picture, p.x, p.y, p.unit, p.unit, p.x, p.y, p.unit, p.unit);
    for (const list of [stage.leaving, stage.pieces]) for (const p of list) {
      if (p.state === HOME || p.seen <= 0) continue;
      const c = Math.cos(p.angle) * p.size, s = Math.sin(p.angle) * p.size, half = p.unit / 2;
      pen.setTransform(c, s, -s, c, p.x + half + p.dx * sharp, p.y + half + p.dy * sharp);
      pen.globalAlpha = p.seen;
      pen.drawImage(p.picture, p.x, p.y, p.unit, p.unit, -half, -half, p.unit, p.unit);
    }
  }

  // ---- what the reader does
  const middle = (place, [cx, cy]) => [cx * place.clientWidth, cy * place.clientHeight];
  const say = (name, text) => { const e = document.querySelector(name); if (e) e.textContent = text; };
  let fallen = 0;

  places.forEach((place) => place.addEventListener("click", (e) => {
    const stage = stages.get(place);
    if (!stage || e.target.closest("button")) return;
    const box = place.getBoundingClientRect(), px = e.clientX - box.left, py = e.clientY - box.top, reach = innerWidth < 700 ? 42 : 85;
    fallen += crash(stage, (p) => Math.hypot(p.left - px, p.above - py) < reach, null, 0.45);
    if (fallen) say("#fallen", `${fallen.toLocaleString("en")} pieces crashed, and a new one came for each.`);
  }));

  document.querySelectorAll("[data-add]").forEach((b) => b.addEventListener("click", () => {
    counted.value = (counted.value + Number(b.dataset.add)) % 1000;
    const place = document.querySelector('[data-shape="count"]');
    place.setAttribute("aria-label", `The count is ${counted.value}`);
    if (stages.has(place)) form(stages.get(place));
  }));

  document.querySelectorAll("[data-till]").forEach((b) => b.addEventListener("click", () => {
    const n = Number(b.dataset.till), place = b.closest(".stage");
    if (b.disabled || !stages.has(place)) return;
    b.disabled = true;
    b.querySelector("small").textContent = "crashed";
    crash(stages.get(place), (p) => p.group === n, middle(place, TREE[0]), 0.4);
    setTimeout(() => { b.disabled = false; b.querySelector("small").textContent = `life ${++lives[n - 1]}`; }, 1000);
  }));

  const nodeButtons = [...document.querySelectorAll("[data-node]")];
  const showNodes = () => nodeButtons.forEach((b, n) => {
    b.querySelector("small").textContent = nodes[n].is_up ? nodes[n].rooms.join(", ") || "no rooms yet" : "off";
    b.setAttribute("aria-pressed", String(!nodes[n].is_up));
  });
  nodeButtons.forEach((b, n) => b.addEventListener("click", () => {
    const place = b.closest(".stage"), others = nodes.filter((o, m) => m !== n && o.is_up);
    if (nodes[n].is_up) {
      if (!others.length) return;
      nodes[n].is_up = false;
      nodes[n].rooms.splice(0).forEach((room, k) => others[k % others.length].rooms.push(room));
    } else nodes[n].is_up = true;
    showNodes();
    if (stages.has(place)) form(stages.get(place));
  }));

  // ---- begin. A shape is put together when it comes into view for the first time.
  const again = () => stages.forEach((stage) => { if (stage.isShown) form(stage, true); });
  new MutationObserver(again).observe(document.documentElement, { attributes: true });
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", again);
  isCalm.addEventListener("change", again);
  Promise.race([document.fonts.load(FACE, "ECITON0123456789"), new Promise((done) => setTimeout(done, 1500))]).then(() => {
    const seen = new IntersectionObserver((entries) => entries.forEach(({ isIntersecting, target }) => {
      if (!isIntersecting) return;
      seen.unobserve(target);
      form(open(target));
    }), { threshold: 0.25 });
    places.forEach((place) => seen.observe(place));
    let width = innerWidth;
    new ResizeObserver(again).observe(document.querySelector(".front main"));
    // The height of a stage can depend on the height of the window.
    addEventListener("resize", () => { if (innerWidth === width) again(); width = innerWidth; });
  });
})();
