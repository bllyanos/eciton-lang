// The front page: water written in letters, in calm rain. A box of 8 by 15 pixels has one letter, which is as dense as the light
// in its middle. The word, the number, the tree and the cluster lie on that water, and what changes there comes with a ring.
"use strict";
(() => {
  const isCalm = matchMedia("(prefers-reduced-motion: reduce)");
  const places = [...document.querySelectorAll(".stage")];
  if (!places.length) return;

  const RAMP = " .,:;~=+*#%@", LINE = 12, SPARK = 13, GLYPHS = RAMP + "|'";
  // How much of the ink each tone has. The last two are in yellow.
  const TONES = [0.34, 0.46, 0.62, 0.78, 0.8, 1], YELLOW = 4;
  const PER_SECOND = 30, RING = 2.4;
  const FACE = '900 200px "Archivo", sans-serif';
  const clamp = (x, from, to) => Math.min(to, Math.max(from, x));
  const smooth = (from, to, x) => { const t = clamp((x - from) / (to - from), 0, 1); return t * t * (3 - 2 * t); };
  const random = (from, to) => from + Math.random() * (to - from);

  // ---- what lies on the water. Each one draws on a canvas, in any color.
  const counted = { value: 5 };
  const lives = [1, 1, 1], isDown = [false, false, false];
  const nodes = [{ rooms: ["lobby", "garden"], is_up: true }, { rooms: ["kitchen", "library"], is_up: true }, { rooms: ["attic", "cellar"], is_up: true }];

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

  function circle(pen, x, y, r, thick) {
    pen.lineWidth = thick;
    pen.beginPath();
    pen.arc(x, y, r, 0, 7);
    pen.stroke();
  }

  function road(pen, ax, ay, bx, by, off, thick) {
    const far = Math.hypot(bx - ax, by - ay), ux = (bx - ax) / far, uy = (by - ay) / far;
    pen.lineWidth = thick;
    pen.beginPath();
    pen.moveTo(ax + ux * off, ay + uy * off);
    pen.lineTo(bx - ux * off, by - uy * off);
    pen.stroke();
  }

  // Where the circles are, in parts of the place. The labels in the page stand at the same places.
  const TREE = [[0.5, 0.2], [0.17, 0.76], [0.5, 0.76], [0.83, 0.76]];
  const CLUSTER = [[0.5, 0.23], [0.2, 0.76], [0.8, 0.76]];
  const radius = (w, h, part) => Math.min(w * part, h * part * 1.25);
  const shapes = {
    word: (pen, w, h) => letters(pen, w, h, "ECITON", 9),
    count: (pen, w, h) => letters(pen, w, h * 0.86, String(counted.value), 1.05),
    tree: (pen, w, h) => {
      const r = radius(w, h, 0.125);
      TREE.forEach(([x, y], n) => {
        if (!n || !isDown[n - 1]) circle(pen, x * w, y * h, r, r * 0.24);
        if (n) road(pen, TREE[0][0] * w, TREE[0][1] * h, x * w, y * h, r * 1.35, r * 0.14);
      });
    },
    cluster: (pen, w, h) => {
      const r = radius(w, h, 0.17);
      CLUSTER.forEach(([x, y], n) => {
        if (!nodes[n].is_up) return;
        circle(pen, x * w, y * h, r, r * 0.2);
        CLUSTER.slice(n + 1).forEach(([x2, y2], m) => {
          if (nodes[n + 1 + m].is_up) road(pen, x * w, y * h, x2 * w, y2 * h, r * 1.3, r * 0.12);
        });
      });
    },
    mark: (pen, w, h) => {
      const size = Math.min(w, h) / 76;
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

  // ---- a stage is a grid of letters on a canvas
  const stages = new Map();

  // The lines of text over the water, which stays away from them.
  function lines(stage) {
    const box = stage.place.getBoundingClientRect(), around = stage.isWide ? stage.place.closest(".hero").querySelectorAll("h1, p") : stage.place.querySelectorAll("button, .boss");
    return [...around].flatMap((e) => {
      const text = document.createRange();
      text.selectNodeContents(e);
      return [...text.getClientRects()].filter((r) => r.width > 1).map((r) => [r.left - box.left, r.top - box.top, r.right - box.left, r.bottom - box.top]);
    });
  }

  function open(place) {
    const sheet = document.createElement("canvas");
    sheet.setAttribute("aria-hidden", "true");
    place.prepend(sheet);
    const stage = { place, sheet, pen: sheet.getContext("2d"), isWide: place.dataset.shape === "word", isSeen: false, rings: [], drops: [], due: 0, time: random(0, 60), frame: 0 };
    sheet.addEventListener("contextlost", (e) => e.preventDefault());
    sheet.addEventListener("contextrestored", () => lay(stage));
    if (stage.pen) stages.set(place, stage);
    return stage;
  }

  // Measures the place again, and draws all of it.
  function lay(stage) {
    const { place, sheet, isWide } = stage, w = place.clientWidth, h = place.clientHeight, sharp = Math.min(3, devicePixelRatio || 1);
    if (!w || !h) return;
    const isSmall = innerWidth < 700, cw = Math.round((isSmall ? 6 : 8) * sharp), ch = Math.round((isSmall ? 11 : 15) * sharp);
    const W = cw / sharp, H = ch / sharp, cols = Math.ceil(w / W), rows = Math.ceil(h / H), count = cols * rows;
    Object.assign(stage, { w, h, sharp, cw, ch, W, H, cols, rows, count, unit: isSmall ? 40 : 58 });
    sheet.width = cols * cw; sheet.height = rows * ch;
    sheet.style.width = cols * W + "px"; sheet.style.height = rows * H + "px";

    // The wide one is seen from the side: a line has a scale, which grows towards the reader.
    const texts = lines(stage), deep = 1.5 * h / 0.62 / stage.unit;
    const scale = (y) => isWide ? 0.38 + 0.62 * y / h : 1;
    const far = (y) => isWide ? -deep / scale(y) : (y - h / 2) / stage.unit;
    // The water of the wide one goes from the text above to the text below.
    const hero = place.closest(".hero"), above = place.getBoundingClientRect().top;
    const from = isWide ? hero.querySelector(".lead").getBoundingClientRect().bottom - above : 0, to = isWide ? hero.querySelector(".note").getBoundingClientRect().top - above : h;
    stage.scale = scale;
    stage.worldX = (x, y) => (x - w / 2) / stage.unit / scale(y);
    stage.worldZ = far;
    stage.top = from + 30; stage.bottom = to - 25;
    stage.lineOf = (z) => isWide ? (-deep / z - 0.38) / 0.62 * h : z * stage.unit + h / 2;
    const all = ["x", "z", "a", "b", "c", "slant", "open", "cover", "level", "goal", "at", "ring", "push"];
    for (const name of all) stage[name] = new Float32Array(count);
    stage.touched = new Int32Array(count).fill(-9);
    stage.shown = new Int16Array(count).fill(-1);
    for (let row = 0, i = 0; row < rows; row++) for (let col = 0; col < cols; col++, i++) {
      const px = (col + 0.5) * W, py = (row + 0.5) * H, x = stage.worldX(px, py), z = far(py);
      stage.x[i] = x; stage.z[i] = z;
      stage.a[i] = x * 0.9 + Math.sin(z * 0.6); stage.b[i] = z * 1.1; stage.c[i] = (x + z) * 1.7; stage.slant[i] = 0.6 * Math.cos(z * 0.6);
      let near = 1e9;
      for (const [left, top, right, bottom] of texts) near = Math.min(near, Math.hypot(Math.max(left - px, 0, px - right), Math.max(top - py, 0, py - bottom)));
      const quiet = isWide ? smooth(10, 84, near) : smooth(3, 14, near);
      const edge = isWide ? smooth(from - 20, from + 110, py) * smooth(0, 90, to - py)
        : 1 - smooth(0.62, 1, Math.hypot((px / w - 0.5) * 2, (py / h - 0.5) * 2));
      // Large areas are a little brighter or darker than others, so that wide water does not look the same everywhere.
      const area = isWide ? 0.98 + 0.2 * Math.sin(x * 0.21 + Math.sin(z * 0.5) + 1) + 0.16 * Math.sin(z * 0.83 - x * 0.13) : 1;
      stage.open[i] = quiet * edge * area;
      stage.cover[i] = quiet;
    }
    if (isWide) {
      const high = Math.min((to - from) * 0.5, w * 0.2), middle = from + (to - from) * 0.5;
      stage.word = [middle - high / 2, middle + high / 2];
    }
    paint(stage);
    shape(stage);
    stage.level.set(stage.goal);
    draw(stage);
  }

  // All letters in all tones, to copy from.
  function paint(stage) {
    const { cw, ch } = stage, look = getComputedStyle(document.body), ink = look.getPropertyValue("--strong").trim(), yellow = look.getPropertyValue("--shape").trim();
    const atlas = document.createElement("canvas");
    atlas.width = cw * GLYPHS.length; atlas.height = ch * TONES.length;
    const pen = atlas.getContext("2d");
    pen.font = `500 100px ${look.getPropertyValue("--mono")}`;
    pen.font = `500 ${Math.min(cw * 100 / pen.measureText("#").width, ch)}px ${look.getPropertyValue("--mono")}`;
    pen.textAlign = "center"; pen.textBaseline = "middle";
    TONES.forEach((tone, row) => {
      pen.globalAlpha = tone; pen.fillStyle = row < YELLOW ? ink : yellow;
      [...GLYPHS].forEach((one, n) => {
        pen.save();
        pen.beginPath(); pen.rect(n * cw, row * ch, cw, ch); pen.clip();
        pen.fillText(one, (n + 0.5) * cw, (row + 0.53) * ch);
        pen.restore();
      });
    });
    stage.atlas = atlas;
    stage.shown.fill(-1);
  }

  // Which part of each box the shape covers.
  function shape(stage) {
    const { w, h, W, H, cols, rows, isWide } = stage, picture = document.createElement("canvas");
    const wide = picture.width = isWide ? 1200 : cols * 4, high = picture.height = isWide ? 400 : rows * 6;
    const pen = picture.getContext("2d", { willReadFrequently: true });
    if (!isWide) pen.scale(4 / W, 6 / H);
    shapes[stage.place.dataset.shape](pen, isWide ? wide : w, isWide ? high : h);
    const data = pen.getImageData(0, 0, wide, high).data;
    if (isWide) {
      // It lies on the water, so it is narrower at the back. A ring moves it, and so it is looked up again.
      const [top, bottom] = stage.word, back = stage.worldZ(top), front = stage.worldZ(bottom), half = stage.worldX(w - Math.max(34, w * 0.03), bottom);
      stage.find = (x, z) => {
        const u = Math.floor((x / half + 1) / 2 * wide), v = Math.floor((z - back) / (front - back) * high);
        return u < 0 || v < 0 || u >= wide || v >= high ? 0 : data[(v * wide + u) * 4 + 3] / 255;
      };
    }
    for (let row = 0, i = 0; row < rows; row++) for (let col = 0; col < cols; col++, i++) {
      let sum = 0;
      for (let y = 0; y < 6; y++) for (let x = 0; x < 4; x++) {
        if (isWide) { const py = (row + (y + 0.5) / 6) * H; sum += stage.find(stage.worldX((col + (x + 0.5) / 4) * W, py), stage.worldZ(py)); }
        else sum += data[((row * 6 + y) * wide + col * 4 + x) * 4 + 3] / 255;
      }
      stage.goal[i] = sum / 24;
    }
  }

  // ---- rain. `age` is in seconds since it landed, and below 0 a drop still falls.
  const SPEED = 620;
  function drop(stage) {
    const y = stage.isWide ? random(stage.top, stage.bottom) : random(stage.h * 0.1, stage.h * 0.9), x = random(0.02, 0.98) * stage.w;
    const i = Math.floor(y / stage.H) * stage.cols + Math.floor(x / stage.W);
    if (stage.open[i] < 0.35) return;
    if (stage.isWide) stage.drops.push({ x, y, above: y }); else ring(stage, x, y, random(0.5, 0.8), 0.7);
  }

  function ring(stage, x, y, size, bright, most = RING) {
    stage.rings.push({ x: stage.worldX(x, y), z: stage.worldZ(y), px: x, py: y, size, bright, most, age: 0 });
  }

  // A ring that brings what has changed: each letter turns when it comes by.
  function change(stage, [x, y]) {
    const { cols, W, H, goal, at, time } = stage, before = goal.slice(), size = Math.hypot(Math.max(x, stage.w - x), Math.max(y, stage.h - y));
    shape(stage);
    if (isCalm.matches) { stage.level.set(goal); return draw(stage); }
    for (let i = 0; i < goal.length; i++) if (goal[i] !== before[i]) at[i] = time + 1.5 * (Math.hypot((i % cols + 0.5) * W - x, (Math.floor(i / cols) + 0.5) * H - y) / (0.9 * size)) ** 2;
    ring(stage, x, y, size / stage.unit, 0.75, 1.5);
  }

  // Letters go one after the other, in no order.
  function fall(stage) {
    const { goal, at, time } = stage, before = goal.slice();
    shape(stage);
    if (isCalm.matches) { stage.level.set(goal); return draw(stage); }
    for (let i = 0; i < goal.length; i++) if (goal[i] !== before[i]) at[i] = time + random(0, 0.35);
  }

  // ---- time
  function step(stage, passed) {
    stage.time += passed;
    stage.frame++;
    stage.due += passed * (stage.isWide ? clamp(stage.w * stage.h / 300000, 0.9, 7) : 0.3);
    for (; stage.due >= 1; stage.due--) drop(stage);
    for (const one of stage.drops) {
      one.above -= SPEED * stage.scale(one.y) * passed;
      if (one.above <= 0) ring(stage, one.x, one.y, random(1.1, 1.9), 1);
    }
    stage.drops = stage.drops.filter((one) => one.above > 0);
    for (const one of stage.rings) one.age += passed;
    stage.rings = stage.rings.filter((one) => one.age < one.most);
  }

  // What the rings add to each letter.
  function spread(stage) {
    const { cols, rows, W, H, x, z, touched, frame, unit } = stage;
    for (const one of stage.rings) {
      const age = one.age / one.most, front = one.size * (0.06 + 0.84 * Math.sqrt(age)), thick = Math.min(0.15, 0.13 * one.size) + 0.02 * one.size;
      const reach = front + 2 * thick, s = stage.scale(one.py), wide = reach * unit * s;
      const top = Math.max(0, Math.floor(stage.lineOf(one.z - reach) / H)), bottom = Math.min(rows - 1, Math.ceil(stage.lineOf(one.z + reach) / H));
      const left = Math.max(0, Math.floor((one.px - wide * 1.25) / W)), right = Math.min(cols - 1, Math.ceil((one.px + wide * 1.25) / W));
      for (let row = top; row <= bottom; row++) for (let col = left; col <= right; col++) {
        const i = row * cols + col, far = Math.hypot(x[i] - one.x, z[i] - one.z), outer = (far - front) / thick, inner = (far - front * 0.45) / (thick * 0.7);
        const light = (Math.exp(-outer * outer) + (age > 0.15 && one.size < 2 ? 0.3 * Math.exp(-inner * inner) : 0)) * (1 - age) * one.bright;
        if (light < 0.03) continue;
        if (touched[i] !== frame) { stage.ring[i] = 0; stage.push[i] = 0; }
        touched[i] = frame;
        stage.ring[i] = Math.max(stage.ring[i], light);
        stage.push[i] += outer * Math.exp(-outer * outer) * (1 - age) * 0.3;
      }
    }
  }

  function put(stage, i, code) {
    if (stage.shown[i] === code) return;
    stage.shown[i] = code;
    const { pen, cols, cw, ch } = stage, x = i % cols * cw, y = Math.floor(i / cols) * ch, n = code % 16;
    pen.clearRect(x, y, cw, ch);
    if (n) pen.drawImage(stage.atlas, n * cw, (code >> 4) * ch, cw, ch, x, y, cw, ch);
  }

  function draw(stage) {
    const { cols, rows, count, frame, touched, level, goal, at, time, open: open_, cover, isWide } = stage, t = time * 0.7, isAll = isCalm.matches || stage.shown[0] < 0;
    const above = new Map();
    spread(stage);
    // Drops, and the few letters that jump up where one has landed.
    for (const one of stage.drops) {
      const col = Math.floor(one.x / stage.W), row = Math.floor((one.y - one.above) / stage.H);
      for (let n = 0; n < 2; n++) if (row - n >= 0 && row - n < rows) above.set((row - n) * cols + col, LINE + 16 * (1 - n));
    }
    if (isWide) for (const one of stage.rings) if (one.age > 0.05 && one.age < 0.26) {
      const col = Math.floor(one.px / stage.W), row = Math.floor(one.py / stage.H) - 1, out = one.age < 0.15 ? 1 : 2;
      for (const side of [-out, out]) if (row >= 0 && col + side >= 0 && col + side < cols) above.set(row * cols + col + side, SPARK + 16 * 2);
    }
    for (let i = 0; i < count; i++) {
      const isTouched = touched[i] === frame, isMoving = level[i] !== goal[i];
      // The waves are slow, so each letter is looked at ten times a second. Where something happens, at every picture.
      if (!isAll && !isTouched && !isMoving && touched[i] !== frame - 1 && (i * 7 + frame) % 3) continue;
      if (isMoving && time >= at[i]) { level[i] += (goal[i] - level[i]) * 0.4; if (Math.abs(goal[i] - level[i]) < 0.02) level[i] = goal[i]; }
      const a = stage.a[i] + t * 0.8, b = stage.b[i] - t * 0.6, c = stage.c[i] + t * 1.1, ca = Math.cos(a), cc = 0.17 * Math.cos(c);
      const wave = 0.08 * Math.sin(a) + 0.07 * Math.sin(b) + 0.05 * Math.sin(c);
      const side = -0.3 * (0.144 * ca + cc) - 0.4 * (0.16 * stage.slant[i] * ca + 0.154 * Math.cos(b) + cc);
      let light = Math.max(0, 0.16 + 0.55 * wave + 0.5 * Math.max(0, side)) * open_[i], on = level[i], isYellow = false;
      const more = isTouched ? stage.ring[i] * open_[i] : 0;
      if (isTouched && isWide) { const push = stage.push[i]; if (push > 0.02 || push < -0.02) on = stage.find(stage.x[i] + push, stage.z[i] + push); }
      if (on > 0.04) light = Math.max(light, on * cover[i] * clamp(0.72 + 1.1 * wave + 0.5 * side - 0.3 * more, 0.3, 0.95));
      if (more * 0.95 > light) { light = more * 0.95; isYellow = light > 0.42; }
      const n = Math.floor(Math.min(light, 0.999) * 12);
      put(stage, i, n ? n + 16 * (isYellow ? YELLOW + (light > 0.55 ? 1 : 0) : light < 0.17 ? 0 : light < 0.27 ? 1 : light < 0.5 ? 2 : 3) : 0);
    }
    // They are marked as touched, so that the water comes back there with the next picture.
    for (const [i, code] of above) if (cover[i] > 0.6) { put(stage, i, code); touched[i] = frame; }
  }

  let before = 0, asked = 0;
  const isRunning = () => !isCalm.matches && !document.hidden && [...stages.values()].some((stage) => stage.isSeen);
  function wake() { if (!asked && isRunning()) { before = performance.now(); asked = requestAnimationFrame(next); } }
  function next(now) {
    asked = isRunning() ? requestAnimationFrame(next) : 0;
    // A little earlier is fine, or a screen of 60 pictures would give 20.
    if (now - before < 1000 / PER_SECOND - 4) return;
    const passed = Math.min(0.1, (now - before) / 1000);
    before = now;
    for (const stage of stages.values()) if (stage.isSeen && stage.count) { step(stage, passed); draw(stage); }
  }

  // ---- what the reader does
  const middle = (place, [cx, cy]) => [cx * place.clientWidth, cy * place.clientHeight];

  places.forEach((place) => (place.closest(".hero") || place).addEventListener("click", (e) => {
    const stage = stages.get(place), box = place.getBoundingClientRect();
    if (stage && !isCalm.matches && !e.target.closest("button, a")) ring(stage, e.clientX - box.left, e.clientY - box.top, stage.isWide ? 1.9 : 1.3, 1);
  }));

  document.querySelectorAll("[data-add]").forEach((b) => b.addEventListener("click", () => {
    counted.value = (counted.value + Number(b.dataset.add)) % 1000;
    const place = document.querySelector('[data-shape="count"]');
    place.setAttribute("aria-label", `The count is ${counted.value}`);
    if (stages.has(place)) change(stages.get(place), middle(place, [0.5, 0.96]));
  }));

  document.querySelectorAll("[data-till]").forEach((b) => b.addEventListener("click", () => {
    const n = Number(b.dataset.till) - 1, stage = stages.get(b.closest(".stage"));
    if (b.disabled || !stage) return;
    b.disabled = isDown[n] = true;
    b.querySelector("small").textContent = "crashed";
    fall(stage);
    setTimeout(() => { isDown[n] = false; change(stage, middle(stage.place, TREE[0])); }, 600);
    setTimeout(() => { b.disabled = false; b.querySelector("small").textContent = `life ${++lives[n]}`; }, 1300);
  }));

  const nodeButtons = [...document.querySelectorAll("[data-node]")];
  const showNodes = () => nodeButtons.forEach((b, n) => {
    b.querySelector("small").textContent = nodes[n].is_up ? nodes[n].rooms.join(", ") || "no rooms yet" : "off";
    b.setAttribute("aria-pressed", String(!nodes[n].is_up));
  });
  nodeButtons.forEach((b, n) => b.addEventListener("click", () => {
    const stage = stages.get(b.closest(".stage")), others = nodes.filter((o, m) => m !== n && o.is_up);
    if (nodes[n].is_up) {
      if (!others.length) return;
      nodes[n].is_up = false;
      nodes[n].rooms.splice(0).forEach((room, k) => others[k % others.length].rooms.push(room));
    } else nodes[n].is_up = true;
    showNodes();
    if (stage) nodes[n].is_up ? change(stage, middle(stage.place, CLUSTER[n])) : fall(stage);
  }));

  // ---- begin
  const again = () => stages.forEach((stage) => { if (stage.count) { paint(stage); draw(stage); } });
  new MutationObserver(again).observe(document.documentElement, { attributes: true, attributeFilter: ["class", "data-theme"] });
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", again);
  isCalm.addEventListener("change", wake);
  document.addEventListener("visibilitychange", wake);
  Promise.race([document.fonts.load(FACE, "ECITON0123456789"), new Promise((done) => setTimeout(done, 1500))]).catch(() => {}).then(() => {
    const seen = new IntersectionObserver((entries) => {
      entries.forEach(({ isIntersecting, target }) => { stages.get(target).isSeen = isIntersecting; });
      wake();
    });
    const measured = new ResizeObserver((entries) => entries.forEach(({ target }) => lay(stages.get(target))));
    for (const place of places) {
      const stage = open(place);
      if (!stage.pen) continue;
      lay(stage);
      // It has rained before the page was opened, also where nothing moves.
      if (stage.count && stage.isWide) {
        for (let n = 0; n < 45; n++) step(stage, 0.1);
        if (isCalm.matches) draw(stage);
      }
      seen.observe(place);
      measured.observe(place);
    }
  });
})();
