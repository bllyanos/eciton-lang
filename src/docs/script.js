const $ = (id) => document.getElementById(id);
const all = (what, from = document) => [...from.querySelectorAll(what)];
const page = document.documentElement;

// ---- how it looks

const wants_dark = matchMedia("(prefers-color-scheme: dark)");
const is_dark = () => (page.dataset.theme ? page.dataset.theme === "dark" : wants_dark.matches);
const show_theme = () => page.classList.toggle("is-dark", is_dark());
const keep = (name, value) => {
  page.dataset[name] = value;
  localStorage.setItem(name, value);
};
/** Fades from what is there to what `change` makes of it, where a browser can. */
const fade = (change) => (document.startViewTransition ? document.startViewTransition(change) : change());

$("theme").onclick = () => keep("theme", is_dark() ? "light" : "dark"), show_theme();
$("theme").addEventListener("click", show_theme);
wants_dark.addEventListener("change", show_theme);
$("font").onclick = () => fade(() => keep("font", page.dataset.font === "plain" ? "serif" : "plain"));

// ---- the menu, which comes from below on a phone

const menu = $("menu");
/** Where one is stands in the middle, if it cannot be seen from the top. */
const show_current = () => {
  const now = all("details[open] [aria-current]", menu).at(-1);
  if (!now) return;
  const from_top = now.getBoundingClientRect().top - menu.getBoundingClientRect().top + menu.scrollTop;
  if (from_top < menu.scrollTop || from_top > menu.scrollTop + menu.clientHeight - 40) menu.scrollTop = from_top - menu.clientHeight / 2;
};
const open_menu = (is_open) => {
  menu.classList.toggle("open", is_open);
  $("open-menu").setAttribute("aria-expanded", is_open);
  if (is_open) show_current();
};
$("open-menu").onclick = () => open_menu(!menu.classList.contains("open"));
$("dim").onclick = () => open_menu(false);
document.addEventListener("keydown", (e) => { if (e.key === "Escape") open_menu(false); });

// ---- every page anew: code to copy, and the part that is being read

let mark = () => {};
addEventListener("scroll", () => mark(), { passive: true });

const begin = () => {
  for (const pre of all("pre.code:not(.numbered)", $("content"))) {
    const box = Object.assign(document.createElement("div"), { className: "box" });
    const button = Object.assign(document.createElement("button"), { className: "copy raised", type: "button", title: "Copy" });
    button.setAttribute("aria-label", "Copy");
    button.onclick = async () => {
      const typed = all(".typed", pre).map((l) => l.textContent).join("\n");
      await navigator.clipboard.writeText(typed || pre.textContent.replaceAll("\u200b", ""));
      button.classList.add("done");
      setTimeout(() => button.classList.remove("done"), 1500);
    };
    pre.replaceWith(box);
    box.append(pre, button);
  }
  const parts = new Map(all(".parts a").map((a) => [a.hash.slice(1), a]));
  const heads = all("article :is(h2, h3)").filter((h) => parts.has(h.id));
  let last = null;
  mark = () => {
    const is_end = innerHeight + scrollY >= page.scrollHeight - 4 && scrollY > 0;
    const now = parts.get((is_end ? heads.at(-1) : heads.findLast((h) => h.getBoundingClientRect().top < 140))?.id) ?? parts.get("content");
    if (now === last) return;
    last?.classList.remove("now");
    now?.classList.add("now");
    // Only the list itself moves: `scrollIntoView` would take the page along.
    const list = now?.closest(".parts");
    if (list && list.scrollHeight > list.clientHeight) list.scrollTop = now.offsetTop - list.clientHeight / 2;
    last = now;
  };
  mark();
};

// ---- from page to page without a new start, so the menu stays where it is

const root = () => new URL(document.body.dataset.root, location.href).href;
const pages = new Map();
/** The page behind a link, asked for as soon as somebody points at it. */
const fetch_page = (url) => {
  const at = url.split("#")[0];
  if (!pages.has(at)) {
    const page = fetch(at).then((r) => (r.ok ? r.text() : Promise.reject(r.status))).then((text) => new DOMParser().parseFromString(text, "text/html"));
    page.catch(() => pages.delete(at));
    pages.set(at, page);
    if (pages.size > 40) pages.delete(pages.keys().next().value);
  }
  return pages.get(at);
};
const is_own = (a) => a && !a.target && !a.hasAttribute("download") && a.protocol.startsWith("http") && a.href.startsWith(root()) && /(\.html|\/)$/.test(a.pathname);
const style_of = (page) => page.querySelector("link[rel=stylesheet]")?.getAttribute("href").split("?")[1];

let latest = 0;
const go = async (url, y) => {
  const mine = ++latest;
  let next;
  try { next = await fetch_page(url); } catch { return void (location.href = url); }
  if (mine !== latest) return;
  // The page in front has a look of its own, and after a change of the site everything is new.
  if (next.body.classList.contains("front") || document.body.classList.contains("front") || style_of(next) !== style_of(document)) return void (location.href = url);
  if (y === undefined) {
    history.replaceState({ y: scrollY }, "");
    history.pushState({ y: 0 }, "", url);
  }
  const swap = () => {
    document.title = next.title;
    document.body.className = next.body.className;
    document.body.dataset.root = next.body.dataset.root;
    const was = menu.scrollTop;
    for (const what of [".tabs", ".menu", "main", ".aside"]) document.querySelector(what).innerHTML = next.querySelector(what).innerHTML;
    document.querySelector(".name").setAttribute("href", next.querySelector(".name").getAttribute("href"));
    menu.scrollTop = was;
    show_current();
    begin();
    const part = location.hash && $(decodeURIComponent(location.hash.slice(1)));
    if (y === undefined && part) part.scrollIntoView();
    else scrollTo({ top: y ?? 0, behavior: "instant" });
    mark();
  };
  open_menu(false);
  $("searching").close();
  await fade(swap)?.updateCallbackDone;
  $("content").tabIndex = -1;
  $("content").focus({ preventScroll: true });
};

if (location.protocol.startsWith("http")) {
  history.scrollRestoration = "manual";
  const kept = history.state?.y;
  if (kept) scrollTo(0, kept);
  let wait;
  addEventListener("scroll", () => { clearTimeout(wait); wait = setTimeout(() => history.replaceState({ y: scrollY }, ""), 150); }, { passive: true });
  let shown = location.pathname;
  document.addEventListener("click", (e) => {
    const a = e.target.closest("a");
    if (e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || !is_own(a)) return;
    if (a.pathname === location.pathname && a.hash) return open_menu(false), $("searching").close();
    e.preventDefault();
    shown = a.pathname;
    go(a.href);
  });
  addEventListener("popstate", (e) => {
    if (location.pathname === shown) return location.hash ? $(decodeURIComponent(location.hash.slice(1)))?.scrollIntoView() : scrollTo(0, e.state?.y ?? 0);
    shown = location.pathname;
    go(location.href, e.state?.y ?? 0);
  });
  for (const what of ["pointerover", "touchstart", "focusin"]) document.addEventListener(what, (e) => { const a = e.target.closest?.("a"); if (is_own(a)) fetch_page(a.href).catch(() => {}); }, { passive: true });
}

// ---- search

const input = $("search");
const found = $("found");
let chosen = 0;

/** How well a part of a page fits: its name counts more than its text. */
const score = ([title, page, , text], words) => {
  const name = title.split("(")[0].toLowerCase();
  const full = `${page}.${name}`.toLowerCase();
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
  const links = all("a", found);
  if (!links.length) return;
  chosen = (i + links.length) % links.length;
  links.forEach((a, n) => a.setAttribute("aria-selected", n === chosen));
  links[chosen].scrollIntoView({ block: "nearest" });
};

const look = () => {
  const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
  found.replaceChildren();
  if (!words.length) return;
  const fits = window.PAGES.map((p) => [score(p, words), p]).filter(([n]) => n).sort((a, b) => b[0] - a[0]).slice(0, 30);
  for (const [, [title, page, url, text]] of fits) {
    const a = document.createElement("a");
    a.href = root() + url;
    a.role = "option";
    a.append(title);
    if (page !== title) a.append(Object.assign(document.createElement("small"), { textContent: page }));
    a.append(Object.assign(document.createElement("span"), { textContent: text }));
    a.onpointermove = () => { if (a.ariaSelected !== "true") all("a", found).forEach((b, n) => { b.setAttribute("aria-selected", a === b); if (a === b) chosen = n; }); };
    found.append(a);
  }
  if (!fits.length) found.append(Object.assign(document.createElement("p"), { textContent: "Nothing has these words." }));
  choose(0);
};

const open_search = () => {
  open_menu(false);
  if (!$("searching").open) $("searching").showModal();
  input.select();
};
$("open-search").onclick = open_search;
input.oninput = look;
input.onkeydown = (e) => {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    choose(chosen + (e.key === "ArrowDown" ? 1 : -1));
  } else if (e.key === "Enter") all("a", found)[chosen]?.click();
};
// The space around it belongs to the dialog as well.
$("searching").onclick = (e) => { if (e.target === e.currentTarget) e.currentTarget.close(); };
document.addEventListener("keydown", (e) => {
  const is_typing = /^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName);
  if ((e.key === "k" && (e.ctrlKey || e.metaKey)) || (e.key === "/" && !is_typing && !e.ctrlKey && !e.metaKey)) e.preventDefault(), open_search();
});
// Whoever goes back finds the page as it was left.
addEventListener("pageshow", (e) => { if (e.persisted) open_menu(false), $("searching").close(); });

show_theme();
begin();
show_current();
