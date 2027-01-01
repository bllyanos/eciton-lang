// The colony of the front page. Some thousand ants form what the text is about: a word, a number, a tree, a cluster. They walk with the reader,
// from one shape to the next, and a click makes those below the mouse crash. Only the browser does this, and no server.
"use strict";
(() => {
  const isCalm = matchMedia("(prefers-reduced-motion: reduce)");
  const places = [...document.querySelectorAll(".stage")];
  if (!places.length) return;

  // ---- what they form. Each one draws on a canvas, and the ants stand where it is black.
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
      const up = nodes.filter((n) => n.is_up).length;
      CLUSTER.forEach(([x, y], n) => {
        if (!nodes[n].is_up) return;
        ring(pen, x * w, y * h, r, r * (up === 3 ? 0.3 : 0.46));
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

  // ---- the ants
  const MANY = innerWidth < 700 ? 1300 : 3000;
  const WALKS = 0, STANDS = 1, FALLS = 2, WAITS = 3, MARCHES = 4;
  const all = (fill) => new Float32Array(MANY).fill(fill || 0);
  const x = all(), y = all(), angle = all(), size = all(1), seen = all(1), toX = all(), toY = all(), toAngle = all(), pace = all(), phase = all(), rest = all(), speedX = all(), speedY = all();
  const state = new Uint8Array(MANY), part = new Int16Array(MANY).fill(-1);
  const random = (from, to) => from + Math.random() * (to - from);
  for (let i = 0; i < MANY; i++) { pace[i] = random(0.75, 1.3); phase[i] = random(0, 100); }

  let wide = 0, high = 0, top = scrollY, current = null, length = 14, ready = false;
  let mouseX = -1e4, mouseY = -1e4;
  const sheet = document.createElement("canvas"), draft = document.createElement("canvas");
  sheet.id = "colony";
  sheet.setAttribute("aria-hidden", "true");

  // The points of a shape, in pixels of the page, with about as many as there are ants.
  function points(place) {
    const box = place.getBoundingClientRect(), w = Math.round(box.width), h = Math.round(box.height);
    if (w < 20 || h < 20) return { list: [], gap: 8 };
    draft.width = w; draft.height = h;
    const pen = draft.getContext("2d", { willReadFrequently: true });
    shapes[place.dataset.shape](pen, w, h);
    const data = pen.getImageData(0, 0, w, h).data;
    let area = 0;
    for (let n = 3; n < data.length; n += 16) if (data[n] > 127) area += 4;
    const gap = Math.max(Math.sqrt(area / (MANY * 0.95)), innerWidth < 700 ? 4.2 : 5);
    const list = [], left = box.left, above = box.top + scrollY;
    for (let row = 0, py = gap / 2; py < h; py += gap * 0.87, row++) {
      for (let px = gap / 2 + (row % 2) * gap / 2; px < w; px += gap) {
        const qx = px + random(-0.28, 0.28) * gap, qy = py + random(-0.28, 0.28) * gap;
        const at = (Math.floor(qy) * w + Math.floor(qx)) * 4 + 3;
        if (qx >= 0 && qy >= 0 && data[at] > 127) list.push([left + qx, above + qy, circle(place.dataset.shape, qx, qy, w, h)]);
      }
    }
    return { list, gap };
  }

  // The number of the circle that a point belongs to.
  function circle(shape, px, py, w, h) {
    const centers = shape === "tree" ? TREE : shape === "cluster" ? CLUSTER : [];
    const r = radius(w, h, shape === "tree" ? 0.16 : 0.22);
    return centers.findIndex(([cx, cy]) => Math.hypot(px - cx * w, py - cy * h) < r);
  }

  // Gives every ant a place in a shape. Whoever is near a free one takes that, so only as many walk as have to.
  function form(place) {
    current = place;
    const { list, gap } = points(place);
    length = Math.min(Math.max(gap * 1.75, 9), 19);
    for (let n = list.length - 1; n > 0; n--) { const m = Math.floor(Math.random() * (n + 1)); [list[n], list[m]] = [list[m], list[n]]; }
    const cell = gap * 1.5, cells = new Map();
    const free = [];
    for (let i = 0; i < MANY; i++) {
      if (state[i] === FALLS || state[i] === WAITS) { free.push(i); continue; }
      const key = Math.floor(x[i] / cell) + ":" + Math.floor(y[i] / cell);
      if (cells.has(key)) cells.get(key).push(i); else cells.set(key, [i]);
    }
    const open = [];
    for (const p of list) {
      const near = cells.get(Math.floor(p[0] / cell) + ":" + Math.floor(p[1] / cell));
      if (near && near.length) send(near.pop(), p); else open.push(p);
    }
    for (const left of cells.values()) free.push(...left);
    for (let n = free.length - 1; n > 0; n--) { const m = Math.floor(Math.random() * (n + 1)); [free[n], free[m]] = [free[m], free[n]]; }
    free.forEach((i, n) => {
      if (n < open.length) send(i, open[n]);
      else { state[i] = MARCHES; part[i] = -1; seen[i] = n - open.length < 110 ? 1 : 0; }
    });
    if (isCalm.matches) { settle(); draw(); }
  }

  function send(i, [px, py, group]) {
    toX[i] = px; toY[i] = py; part[i] = group; toAngle[i] = random(0, 6.283);
    if (state[i] === FALLS || state[i] === WAITS) return;
    if (state[i] === MARCHES) seen[i] = 1;
    // Nobody walks for longer than it takes to read a line.
    if (y[i] < top - 700) y[i] = top - random(20, 500);
    if (y[i] > top + high + 700) y[i] = top + high + random(20, 500);
    state[i] = WALKS;
  }

  function settle() {
    for (let i = 0; i < MANY; i++) {
      if (state[i] === MARCHES) { seen[i] = 0; continue; }
      x[i] = toX[i]; y[i] = toY[i]; angle[i] = toAngle[i]; state[i] = STANDS; seen[i] = 1; size[i] = length;
    }
  }

  // ---- crashes. Who falls comes back from `from` after a moment, as a new one.
  let fallen = 0;
  function crash(which, from, pause) {
    let count = 0;
    for (let i = 0; i < MANY; i++) {
      if (state[i] === FALLS || state[i] === WAITS || state[i] === MARCHES || !which(i)) continue;
      const way = random(0, 6.283), fast = random(30, 260);
      speedX[i] = Math.cos(way) * fast; speedY[i] = Math.sin(way) * fast;
      state[i] = FALLS; rest[i] = pause + random(0, 0.5);
      back[i] = from;
      count++;
    }
    fallen += count;
    if (isCalm.matches) { settle(); draw(); }
    return count;
  }
  const back = new Array(MANY).fill(null);

  // ---- time
  let before = 0, time = 0;
  function move(passed) {
    time += passed;
    const soft = 1 - Math.exp(-passed * 9), slow = 1 - Math.exp(-passed * 5);
    const edge = wide - (wide < 700 ? 9 : 26), lap = high + 240;
    for (let i = 0; i < MANY; i++) {
      size[i] += (length - size[i]) * slow;
      const s = state[i];
      if (s === STANDS) {
        // They hold on to each other, and make room for the mouse.
        let px = toX[i] + Math.sin(time * 2.1 * pace[i] + phase[i]) * 0.7, py = toY[i] + Math.cos(time * 1.7 * pace[i] + phase[i] * 2) * 0.7;
        const dx = px - mouseX, dy = py - mouseY, far = dx * dx + dy * dy;
        if (far < 4900) { const d = Math.sqrt(far) || 1, by = (70 - d) * 0.75; px += dx / d * by; py += dy / d * by; }
        x[i] += (px - x[i]) * soft; y[i] += (py - y[i]) * soft;
        angle[i] += Math.sin(time * 1.3 * pace[i] + phase[i]) * 0.004;
        if (Math.random() < 0.00012) { toAngle[i] = angle[i] + random(-1.5, 1.5); }
      } else if (s === WALKS) {
        const dx = toX[i] - x[i], dy = toY[i] - y[i], far = Math.hypot(dx, dy);
        if (far < 5) { state[i] = STANDS; continue; }
        const fast = Math.min(Math.max(far * 3.1, 120), 2400) * pace[i];
        const way = Math.atan2(dy, dx) + Math.sin(phase[i] + time * 3 + far * 0.012) * Math.min(0.85, far / 320);
        let off = way - angle[i];
        off -= Math.round(off / 6.28319) * 6.28319;
        angle[i] += off * Math.min(1, passed * 14);
        const go = far < 50 ? Math.atan2(dy, dx) : angle[i], by = Math.min(far, fast * passed);
        x[i] += Math.cos(go) * by; y[i] += Math.sin(go) * by;
        phase[i] += by * 0.012;
      } else if (s === FALLS) {
        x[i] += speedX[i] * passed; y[i] += speedY[i] * passed;
        speedX[i] *= 1 - passed * 4; speedY[i] *= 1 - passed * 4;
        angle[i] += speedX[i] * passed * 0.05;
        seen[i] -= passed * 1.5;
        if (seen[i] <= 0) { seen[i] = 0; state[i] = WAITS; }
      } else if (s === WAITS) {
        rest[i] -= passed;
        if (rest[i] > 0) continue;
        const from = back[i] && back[i]();
        if (from) { x[i] = from[0] + random(-9, 9); y[i] = from[1] + random(-9, 9); }
        else { x[i] = Math.random() < 0.5 ? -20 : wide + 20; y[i] = toY[i] + random(-160, 160); }
        seen[i] = 1; size[i] = 2; state[i] = WALKS;
      } else {
        // Nobody needs them now: they march along the edge of the page, always where it is visible.
        const way = phase[i] * 97.3 + time * 62 * pace[i];
        const lane = way - Math.floor((way - top + 120) / lap) * lap;
        const px = edge + Math.sin(lane * 0.011) * 7 + Math.sin(phase[i] * 9) * 4;
        if (Math.abs(lane - y[i]) > 300 || Math.abs(px - x[i]) < 6) { x[i] = px; y[i] = lane; } else { x[i] += (px - x[i]) * slow; y[i] += (lane - y[i]) * slow; }
        angle[i] = 1.5708 - Math.cos(lane * 0.011) * 0.08;
      }
    }
  }

  // ---- the picture: one call draws all of them
  const gl = sheet.getContext("webgl2", { alpha: true, antialias: false, premultipliedAlpha: true });
  if (!gl) { document.body.classList.add("plain"); return; }
  const data = new Float32Array(MANY * 6);
  let uSize, uInk, buffer;

  // An ant that looks to the right, four times with other legs.
  function pictures() {
    const cell = 128, c = document.createElement("canvas");
    c.width = cell * 4; c.height = cell;
    const pen = c.getContext("2d");
    pen.fillStyle = pen.strokeStyle = "#fff";
    pen.lineCap = pen.lineJoin = "round";
    for (let f = 0; f < 4; f++) {
      pen.save();
      pen.translate(cell * f + 64, 64);
      const egg = (ex, ey, rx, ry) => { pen.beginPath(); pen.ellipse(ex, ey, rx, ry, 0, 0, 7); pen.fill(); };
      egg(-32, 0, 23, 15); egg(-5, 0, 5, 5); egg(9, 0, 13, 8); egg(35, 0, 13, 12);
      const swing = Math.sin(f * Math.PI / 2) * 9;
      pen.lineWidth = 5.4;
      [[17, 26], [9, 2], [0, -24]].forEach(([hip, foot], n) => [-1, 1].forEach((side) => {
        const by = (n + (side > 0 ? 1 : 0)) % 2 ? swing : -swing;
        pen.beginPath(); pen.moveTo(hip, side * 5); pen.lineTo(hip + foot * 0.55 + by * 0.5, side * 29); pen.lineTo(hip + foot + by, side * 50); pen.stroke();
      }));
      pen.lineWidth = 4;
      [-1, 1].forEach((side) => { pen.beginPath(); pen.moveTo(43, side * 6); pen.lineTo(48, side * 22); pen.lineTo(61, side * (26 + swing * 0.3)); pen.stroke(); });
      pen.restore();
    }
    return c;
  }

  function prepare() {
    const shader = (kind, text) => { const s = gl.createShader(kind); gl.shaderSource(s, "#version 300 es\nprecision highp float;\n" + text); gl.compileShader(s); return s; };
    const program = gl.createProgram();
    gl.attachShader(program, shader(gl.VERTEX_SHADER, `
      in vec4 aAnt; in vec2 aLook; uniform vec2 uSize; out vec2 vAt; out float vSeen;
      void main() {
        vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
        vec2 p = (corner - 0.5) * aAnt.w;
        float c = cos(aAnt.z), s = sin(aAnt.z);
        vec2 at = aAnt.xy + vec2(c * p.x - s * p.y, s * p.x + c * p.y);
        gl_Position = vec4(at / uSize * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
        vAt = vec2((corner.x + aLook.x) / 4.0, corner.y); vSeen = aLook.y;
      }`));
    gl.attachShader(program, shader(gl.FRAGMENT_SHADER, `
      in vec2 vAt; in float vSeen; uniform sampler2D uAnt; uniform vec3 uInk; out vec4 color;
      void main() { float a = smoothstep(0.12, 0.62, texture(uAnt, vAt).a) * vSeen; color = vec4(uInk * a, a); }`));
    gl.linkProgram(program);
    gl.useProgram(program);
    uSize = gl.getUniformLocation(program, "uSize"); uInk = gl.getUniformLocation(program, "uInk");
    buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, data.byteLength, gl.DYNAMIC_DRAW);
    [["aAnt", 4, 0], ["aLook", 2, 16]].forEach(([name, count, from]) => {
      const at = gl.getAttribLocation(program, name);
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, count, gl.FLOAT, false, 24, from);
      gl.vertexAttribDivisor(at, 1);
    });
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, pictures());
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  let ink = [0, 0, 0];
  function colors() {
    const found = getComputedStyle(document.body).getPropertyValue("--ants").trim();
    ink = [1, 3, 5].map((n) => parseInt(found.slice(n, n + 2), 16) / 255);
  }

  function draw() {
    let count = 0;
    for (let i = 0; i < MANY; i++) {
      const py = y[i] - top;
      if (seen[i] <= 0 || py < -30 || py > high + 30) continue;
      const o = count++ * 6, moving = state[i] === WALKS || state[i] === MARCHES;
      data[o] = x[i]; data[o + 1] = py; data[o + 2] = angle[i]; data[o + 3] = size[i] * 1.25;
      data[o + 4] = Math.floor(moving ? time * 16 * pace[i] + phase[i] : phase[i]) & 3; data[o + 5] = seen[i];
    }
    gl.viewport(0, 0, sheet.width, sheet.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    if (!count) return;
    gl.uniform2f(uSize, wide, high);
    gl.uniform3fv(uInk, ink);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, data, 0, count * 6);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
  }

  function step(now) {
    if (isCalm.matches) return;
    top = scrollY;
    move(Math.min(0.05, (now - before) / 1000));
    before = now;
    draw();
    requestAnimationFrame(step);
  }

  // ---- what the reader does
  function look() {
    let best = null, most = 0;
    for (const p of places) {
      const box = p.getBoundingClientRect();
      const visible = (Math.min(box.bottom, high) - Math.max(box.top, 0)) / Math.min(box.height, high);
      if (visible > most) { most = visible; best = p; }
    }
    if (best && best !== current && most > 0.3) form(best);
  }

  function resize() {
    const sharp = Math.min(2, devicePixelRatio || 1);
    wide = document.documentElement.clientWidth; high = innerHeight; top = scrollY;
    sheet.width = Math.round(wide * sharp); sheet.height = Math.round(high * sharp);
    sheet.style.height = high + "px";
    if (ready && current) form(current);
    if (ready) { look(); draw(); }
  }

  const middle = (place, [cx, cy]) => () => { const b = place.getBoundingClientRect(); return [b.left + cx * b.width, b.top + scrollY + cy * b.height]; };
  const say = (name, text) => { const e = document.querySelector(name); if (e) e.textContent = text; };
  const some = (n, one) => `${n.toLocaleString("en")} ${one}${n === 1 ? "" : "s"}`;

  addEventListener("pointermove", (e) => { if (e.pointerType === "mouse") { mouseX = e.clientX; mouseY = e.clientY + scrollY; } }, { passive: true });
  document.addEventListener("pointerleave", () => { mouseX = mouseY = -1e4; });
  document.querySelector(".front main").addEventListener("click", (e) => {
    if (e.target.closest("a, button, pre, video, p, h1, h2")) return;
    const px = e.clientX, py = e.clientY + scrollY;
    if (crash((i) => state[i] === STANDS ? Math.hypot(toX[i] - px, toY[i] - py) < 85 : Math.hypot(x[i] - px, y[i] - py) < 40, null, 0.25)) say("#fallen", `${some(fallen, "ant")} crashed, and a new one came for each.`);
  });

  document.querySelectorAll("[data-add]").forEach((b) => b.addEventListener("click", () => {
    counted.value = (counted.value + Number(b.dataset.add)) % 1000;
    const place = document.querySelector('[data-shape="count"]');
    place.setAttribute("aria-label", `The count is ${counted.value}`);
    form(place);
  }));

  document.querySelectorAll("[data-till]").forEach((b) => b.addEventListener("click", () => {
    const n = Number(b.dataset.till), place = b.closest(".stage");
    if (b.disabled) return;
    if (current !== place) form(place);
    b.disabled = true;
    b.querySelector("small").textContent = "crashed";
    crash((i) => part[i] === n, middle(place, TREE[0]), 0.35);
    setTimeout(() => { b.disabled = false; b.querySelector("small").textContent = `life ${++lives[n - 1]}`; }, 900);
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
    form(place);
  }));

  // ---- the window of Colony runs while it is visible, and not for those who want calm. They have its buttons.
  const film = document.querySelector(".app video");
  if (film) {
    film.controls = isCalm.matches;
    new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return film.pause();
      // A browser that does not allow it gets the buttons.
      if (!isCalm.matches) film.play().catch((e) => { if (e.name === "NotAllowedError") film.controls = true; });
    }, { threshold: 0.3 }).observe(film);
  }

  // ---- begin
  document.body.prepend(sheet);
  prepare();
  colors();
  new MutationObserver(() => { colors(); draw(); }).observe(document.documentElement, { attributes: true });
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => { colors(); draw(); });
  sheet.addEventListener("webglcontextlost", (e) => e.preventDefault());
  sheet.addEventListener("webglcontextrestored", prepare);
  isCalm.addEventListener("change", () => { if (isCalm.matches) { settle(); draw(); } else { before = performance.now(); requestAnimationFrame(step); } });
  addEventListener("scroll", () => { look(); if (isCalm.matches) { top = scrollY; draw(); } }, { passive: true });
  Promise.race([document.fonts.load(FACE, "ECITON0123456789"), new Promise((done) => setTimeout(done, 1500))]).then(() => {
    resize();
    // They come from all sides.
    for (let i = 0; i < MANY; i++) {
      const way = random(0, 6.283), far = Math.max(wide, high) * random(0.55, 1.1);
      x[i] = wide / 2 + Math.cos(way) * far; y[i] = top + high / 2 + Math.sin(way) * far; angle[i] = way + 3.14; size[i] = 14;
    }
    ready = true;
    look();
    new ResizeObserver(resize).observe(document.documentElement);
    before = performance.now();
    if (!isCalm.matches) requestAnimationFrame(step);
  });
})();
