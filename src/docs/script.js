const root = document.body.dataset.root;
const $ = (id) => document.getElementById(id);

$("theme").onclick = () => {
  const now = document.documentElement.dataset.theme || (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
  const next = now === "dark" ? "light" : "dark";
  document.documentElement.dataset.theme = next;
  localStorage.setItem("theme", next);
};

const menu = document.querySelector(".menu");
const current = [...menu.querySelectorAll("[aria-current]")].at(-1);
/** Where one is stands in the middle, if it is not to be seen from the top. */
const show_current = () => { if (current && current.offsetTop > menu.clientHeight) menu.scrollTop = current.offsetTop - menu.clientHeight / 2; };
const open_menu = (is_open) => {
  menu.classList.toggle("open", is_open);
  $("open-menu").setAttribute("aria-expanded", is_open);
  if (is_open) show_current();
};
$("open-menu").onclick = () => open_menu(!menu.classList.contains("open"));
document.addEventListener("keydown", (e) => { if (e.key === "Escape") open_menu(false); });
// Whoever goes back finds the page as it was left, with the menu still open.
addEventListener("pageshow", (e) => { if (e.persisted) open_menu(false); });
show_current();

// ---- copying code

for (const pre of document.querySelectorAll("pre.code")) {
  const box = Object.assign(document.createElement("div"), { className: "box" });
  const button = Object.assign(document.createElement("button"), { className: "copy", type: "button", textContent: "Copy" });
  button.onclick = async () => {
    await navigator.clipboard.writeText(pre.textContent.replaceAll("\u200b", ""));
    button.textContent = "Copied";
    setTimeout(() => (button.textContent = "Copy"), 1500);
  };
  pre.replaceWith(box);
  box.append(pre, button);
}

// ---- search

const input = $("search");
const found = $("found");
let chosen = 0;

/** How well a part of a page fits: its name counts more than its text. */
const score = ([title, page, , text], words) => {
  const name = title.toLowerCase();
  const full = `${page}.${title}`.toLowerCase();
  const rest = text.toLowerCase();
  let sum = 0;
  for (const word of words) {
    if (name === word || full === word) sum += 100;
    else if (name.startsWith(word) || full.startsWith(word)) sum += 40;
    else if (name.includes(word) || full.includes(word)) sum += 20;
    else if (rest.includes(word)) sum += 5;
    else return 0;
  }
  return sum;
};

const choose = (i) => {
  const links = found.querySelectorAll("a");
  if (!links.length) return;
  chosen = (i + links.length) % links.length;
  links.forEach((a, n) => a.setAttribute("aria-selected", n === chosen));
  links[chosen].scrollIntoView({ block: "nearest" });
};

const look = () => {
  const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
  found.hidden = !words.length;
  found.replaceChildren();
  if (!words.length) return;
  const all = window.PAGES.map((p) => [score(p, words), p]).filter(([n]) => n).sort((a, b) => b[0] - a[0]).slice(0, 30);
  for (const [, [title, page, url, text]] of all) {
    const a = document.createElement("a");
    a.href = root + url;
    a.role = "option";
    a.append(title);
    if (page !== title) a.append(Object.assign(document.createElement("small"), { textContent: page }));
    a.append(Object.assign(document.createElement("span"), { textContent: text }));
    found.append(a);
  }
  if (!all.length) found.append(Object.assign(document.createElement("p"), { textContent: "Nothing has these words." }));
  choose(0);
};

input.oninput = look;
input.onfocus = () => (open_menu(false), look());
input.onkeydown = (e) => {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    choose(chosen + (e.key === "ArrowDown" ? 1 : -1));
  } else if (e.key === "Enter") found.querySelectorAll("a")[chosen]?.click();
  else if (e.key === "Escape") input.blur(), (found.hidden = true);
};
found.onclick = () => (found.hidden = true);
document.addEventListener("click", (e) => { if (!e.target.closest(".search")) found.hidden = true; });
document.addEventListener("keydown", (e) => {
  if (e.key === "/" && !/^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName) && !e.ctrlKey && !e.metaKey) e.preventDefault(), input.focus();
});

// ---- which part is being read

const parts = new Map([...document.querySelectorAll(".parts a")].map((a) => [a.hash.slice(1), a]));
if (parts.size) {
  const heads = [...document.querySelectorAll("article :is(h2, h3)")].filter((h) => parts.has(h.id));
  const mark = () => {
    const now = heads.findLast((h) => h.getBoundingClientRect().top < 120) ?? heads[0];
    parts.forEach((a, id) => a.classList.toggle("now", id === now?.id));
  };
  addEventListener("scroll", mark, { passive: true });
  mark();
}
