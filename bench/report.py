#!/usr/bin/env python3
"""Makes report.html: what is done and what is not, from context.md, and the results of bench/http/run.py --save."""
import csv, html, os, re, subprocess

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
read = lambda path: open(f'{root}/{path}').read()
table = lambda name: list(csv.DictReader(read(f'bench/http/results/{name}').splitlines()))
esc = lambda text: re.sub(r'`([^`]+)`', r'<code>\1</code>', html.escape(text, quote=False)).replace('  ', ' ')
short = lambda n: f'{n / 1e6:g}M' if n >= 1e6 else f'{n / 1e3:g}k' if n >= 1e3 else f'{n:g}'

# ---- what is done and what is not
context = read('context.md')
sections = {m[1]: m[2] for m in re.finditer(r'^## (.+?)\n(.*?)(?=^## |\Z)', context, re.M | re.S)}
items = lambda name: re.findall(r'^- \[[ x]\] (.+)$', sections[name], re.M)
todo, later, done, limits = items('Next'), items('Later'), items('Done'), re.findall(r'^- (.+)$', sections['Known limits'], re.M)
tests = re.search(r'(\d+) tests pass', context)[1]


def checklist(rows, ticked):
    mark = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7"/></svg>' if ticked else ''
    out = []
    for row in rows:
        # The first clause is the name of it, and the rest explains.
        m = re.match(r'((?:`[^`]*`|[^`:.])+?)(: |\. |$)(.*)', row)
        name, more = (m[1], m[3]) if m else (row, '')
        out.append(f'<li class="{"done" if ticked else "open"}"><span class="box">{mark}</span><div><b>{esc(name)}</b>{f"<p>{esc(more[:1].upper() + more[1:] if m[2] == ": " else more)}</p>" if more else ""}</div></li>')
    return '<ul class="checks">' + ''.join(out) + '</ul>'


# ---- charts
def runs(rows):
    """The rows of each run, the oldest first."""
    out = {}
    for r in rows: out.setdefault((r['date'], r['commit'], r['threads']), []).append(r)
    return list(out.items())


def bars(rows, key, unit, digits=0):
    """Two bars for each case, on one scale."""
    cases = list(dict.fromkeys(r['case'] for r in rows))
    most = max(float(r[key]) for r in rows)
    out = []
    for case in cases:
        pair = []
        for r in (r for r in rows if r['case'] == case):
            v = float(r[key])
            pair.append(f'<div class="bar" title="{html.escape(case)}, {r["server"]}: {v:,.{digits}f} {unit}"><i class="{r["server"]}" style="width:{v / most * 100:.1f}%"></i><span>{v:,.{digits}f}</span></div>')
        out.append(f'<div class="case"><span>{html.escape(case)}</span><div>{"".join(pair)}</div></div>')
    return f'<div class="bars">{"".join(out)}</div>'


def lines(series, about, tell, ticks, H=330, tells=None):
    """(name, class, [(x, y)]) for each line. `tell` says what a point is."""
    W, L, R, T, B = 860, 48, 130, 12, 34
    if tells: R = 24
    most = max(ticks[-1][0], max(x for _, _, p in series for x, _ in p))
    top = max(y for _, _, p in series for _, y in p)
    step = next(s for s in (n * 10 ** e for e in range(7) for n in (1, 2, 5)) if top / s <= (5 if H > 250 else 4))
    high = step * -int(-top // step)
    X, Y = (lambda v: L + (W - L - R) * v / most), (lambda v: H - B - (H - T - B) * v / high)
    out = [f'<svg class="lines" viewBox="0 0 {W} {H}" role="img" aria-label="{about}">']
    for v in range(0, high + 1, step): out.append(f'<line class="grid" x1="{L}" x2="{W - R}" y1="{Y(v):.1f}" y2="{Y(v):.1f}"/><text x="{L - 8}" y="{Y(v) + 4:.1f}" text-anchor="end">{short(v)}</text>')
    for v, name in ticks: out.append(f'<text x="{X(v):.1f}" y="{H - B + 21}" text-anchor="middle">{name}</text>')
    for i, (name, kind, points) in enumerate(series):
        if tells: tell = tells[i]
        out.append(f'<polyline class="{kind}" points="{" ".join(f"{X(x):.1f},{Y(y):.1f}" for x, y in points)}"/>')
        out += [f'<circle class="{kind}" cx="{X(x):.1f}" cy="{Y(y):.1f}" r="7"><title>{tell(name, x, y)}</title></circle>' for x, y in points]
        out.append(f'<text class="name" x="{W - R + 10}" y="{Y(points[-1][1]) + 4:.1f}">{name}</text>')
    return '\n'.join(out) + '</svg>'


legend = '<p class="legend"><i class="swarm"></i>swarm <i class="go"></i>Go</p>'


def ramp_charts():
    """Connections, and what they do to both servers, one chart below the other."""
    every = runs(table('ramp.csv'))
    (when, commit, threads), rows = every[-1]
    shape = lambda rows: [r['connections'] for r in rows if r['server'] == 'swarm']
    # The run before, if it went up and down in the same way.
    before = [(k, r) for k, r in every[:-1] if shape(r) == shape(rows) and k[2] == threads][-1:]
    seconds = max(int(r['second']) for r in rows)
    ticks = [(v, f'{v} s') for v in range(0, seconds + 1, 5)]
    most = max(int(r['connections']) for r in rows)

    def chart(title, key, unit, H=210):
        points = lambda rows, server: [(int(r['second']), float(r[key])) for r in rows if r['server'] == server and (key == 'mb' or int(r['connections']))]
        series = [(f'swarm at {k[1]}', 'old', points(old, 'swarm')) for k, old in before] + [('swarm', 'swarm', points(rows, 'swarm')), ('Go', 'go', points(rows, 'go'))]
        if key == 'connections': series = [('both', 'plain', [(int(r['second']), int(r['connections'])) for r in rows if r['server'] == 'swarm'])]
        # Names at the end of lines that nearly meet would cover each other, so the legend has them.
        named = [('', kind, points) for _, kind, points in series]
        words = dict((kind, name) for name, kind, _ in series)
        tell = lambda kind: lambda _, x, y: f'{words[kind]}, second {x}: {y:,g} {unit}'
        return f'<h3>{title}</h3>' + lines(named, title, None, ticks, H, [tell(kind) for _, kind, _ in series])

    return f'''<h3 class="big">From 0 to {most:,} connections and back</h3>
<p class="muted">Route and JSON, {when}, commit <code>{commit}</code>, {threads} thread{"s" if threads != "1" else ""} each. Every connection asks again as soon as it has its answer.{f" The dashed line is swarm at <code>{before[0][0][1]}</code>." if before else ""}</p>
{legend}
{chart("Connections", "connections", "connections", 150)}
{chart("Time the server spends on a request, in µs. Less is better", "us", "µs")}
{chart("Requests per second. More is better", "rps", "requests")}
{chart("Latency at the 99th percentile, in ms. Less is better", "p99", "ms")}
{chart("Memory, in MB. Less is better", "mb", "MB")}'''


cases = runs(table('cases.csv'))
(when, commit, threads), last = cases[-1]
value = lambda rows, case, server, key: next((float(r[key]) for r in rows if r['case'] == case and r['server'] == server), None)

memory = runs(table('memory.csv'))
points = lambda rows, server: [(int(r['requests']), float(r['mb'])) for r in rows if r['server'] == server]
curves = [(f'swarm {points(memory[-1][1], "swarm")[-1][1]:.0f} MB', 'swarm', points(memory[-1][1], 'swarm')), (f'Go {points(memory[-1][1], "go")[-1][1]:.0f} MB', 'go', points(memory[-1][1], 'go'))]
if len(memory) > 1: curves.insert(0, (f'swarm at {memory[-2][0][1]}', 'old', points(memory[-2][1], 'swarm')))

names = list(dict.fromkeys(r['case'] for r in last))
history = ''.join(f'<tr><td>{d}</td><td><code>{c}</code></td><td>{t}</td>' + ''.join('<td>' + (f'{v:,.0f}' if (v := value(rows, n, 'swarm', 'rps')) else '') + '</td>' for n in names) + '</tr>' for (d, c, t), rows in reversed(cases))
full = ''.join(f'<tr><td>{r["case"]}</td><td>{r["server"]}</td><td>{int(r["rps"]):,}</td><td>{r["us"]}</td><td>{r["p50"]}</td><td>{r["p99"]}</td><td>{r["mb"]}</td><td>{r["errors"]}</td></tr>' for r in last)
ahead = [n for n in names if value(last, n, 'swarm', 'us') < value(last, n, 'go', 'us')]
behind = [n for n in names if n not in ahead]
total = len(done) + len(todo) + len(later)
state = subprocess.run(['git', 'log', '-1', '--format=%h, %cs'], cwd=root, capture_output=True, text=True).stdout.strip()

page = f'''<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>swarm: progress and benchmarks</title>
<style>
:root {{ color-scheme: light dark; --page: #fcfcfb; --panel: #f4f4f1; --edge: #dcdbd4; --text: #1d1f23; --muted: #5c5f66; --swarm: #2a78d6; --go: #d9652b; --old: #9a9ca1; --good: #26794e; }}
@media (prefers-color-scheme: dark) {{ :root {{ --page: #1a1c20; --panel: #212429; --edge: #373b42; --text: #e8eaed; --muted: #a9adb5; --swarm: #5b9bea; --go: #e08150; --old: #7d828b; --good: #7cc79c; }} }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; background: var(--page); color: var(--text); font: 16px/1.55 system-ui, sans-serif; }}
main {{ max-width: 940px; margin: 0 auto; padding: 40px 24px 80px; }}
h1 {{ font-size: 28px; margin: 0; }} h2 {{ font-size: 21px; margin: 56px 0 4px; }} h3 {{ font-size: 16px; margin: 32px 0 8px; }} h3.big {{ font-size: 18px; margin: 44px 0 4px; }}
p {{ margin: 4px 0; }} .muted, h2 + p {{ color: var(--muted); }}
code {{ font: .9em ui-monospace, Menlo, Consolas, monospace; }}
nav {{ display: flex; flex-wrap: wrap; gap: 4px 20px; margin: 16px 0 0; }} a {{ color: var(--swarm); }}
progress {{ width: 100%; height: 10px; margin: 24px 0 4px; accent-color: var(--good); }}
.checks {{ list-style: none; padding: 0; margin: 12px 0 0; }}
.checks li {{ display: flex; gap: 12px; padding: 9px 0; border-top: 1px solid var(--edge); }}
.checks b {{ font-weight: 600; }} .checks p {{ color: var(--muted); font-size: 15px; margin: 0; }}
.box {{ flex: none; width: 18px; height: 18px; margin-top: 3px; border: 1.5px solid var(--old); border-radius: 4px; }}
.done .box {{ border-color: var(--good); }} .box svg {{ display: block; fill: none; stroke: var(--good); stroke-width: 2; }}
.legend {{ display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 14px; }} .legend i {{ width: 12px; height: 12px; border-radius: 3px; }} .legend i + i, .legend .go {{ margin-left: 12px; }}
i.swarm {{ background: var(--swarm); }} i.go {{ background: var(--go); }}
.case {{ display: grid; grid-template-columns: 190px 1fr; gap: 12px; align-items: center; padding: 7px 0; font-size: 15px; }}
.bar {{ display: flex; align-items: center; gap: 8px; height: 18px; margin: 2px 0; padding-right: 70px; }} .bar i {{ height: 14px; border-radius: 0 4px 4px 0; }} .bar span {{ font-size: 13px; color: var(--muted); margin-right: -70px; }}
.lines {{ display: block; width: 100%; height: auto; font-size: 13px; fill: var(--muted); }} .grid {{ stroke: var(--edge); }} .name {{ fill: var(--text); }}
polyline {{ fill: none; stroke-width: 2; stroke-linejoin: round; }} polyline.swarm {{ stroke: var(--swarm); }} polyline.go {{ stroke: var(--go); }} polyline.plain {{ stroke: var(--muted); }} polyline.old {{ stroke: var(--old); stroke-dasharray: 5 4; }}
circle {{ fill: transparent; }} circle.swarm:hover {{ fill: var(--swarm); }} circle.go:hover {{ fill: var(--go); }} circle.old:hover, circle.plain:hover {{ fill: var(--old); }}
.wide {{ overflow-x: auto; }} table {{ border-collapse: collapse; font-size: 14px; width: 100%; font-variant-numeric: tabular-nums; }}
th, td {{ text-align: right; padding: 6px 10px; border-top: 1px solid var(--edge); }} th {{ font-weight: 600; border: 0; vertical-align: bottom; }} th:first-child, td:first-child {{ text-align: left; padding-left: 0; }}
details {{ margin-top: 16px; }} summary {{ cursor: pointer; color: var(--muted); }}
@media (max-width: 600px) {{ .case {{ grid-template-columns: 1fr; gap: 2px; }} }}
</style>
<main>
<h1>swarm: progress and benchmarks</h1>
<p class="muted">As of {state}. {tests} tests.</p>
<nav><a href="#next">Not done yet</a><a href="#bench">Benchmarks</a><a href="#limits">Known limits</a><a href="#done">Done</a></nav>
<progress max="{total}" value="{len(done)}"></progress>
<p>{len(done)} done, {len(todo)} to come, {len(later)} for later</p>

<h2 id="next">Not done yet</h2>
<p>What comes next, and what waits.</p>
{checklist(todo, False)}
<h3>Later</h3>
{checklist(later, False)}

<h2 id="bench">HTTP server against Go</h2>
<p>The same three routes in swarm and in Go's <code>net/http</code>. {when}, commit <code>{commit}</code>, {threads} thread{"s" if threads != "1" else ""} each.</p>
<p class="muted">Needs less server time than Go: {"; ".join(ahead) or "nowhere"}. Needs more: {"; ".join(behind) or "nowhere"}. Between runs these numbers move by about 10 %, so small differences mean nothing.</p>

{ramp_charts()}

<h3 class="big">With a fixed number of connections</h3>
<p class="muted">100 connections, where nothing else is said.</p>
<h3>Time the server spends on a request, in µs. Less is better</h3>
{legend}{bars(last, 'us', 'µs', 1)}
<h3>Requests per second. More is better</h3>
<p class="muted">{"Server and client shared one core here, so this says how fast both are together." if threads == "1" else ""}</p>
{legend}{bars(last, 'rps', 'requests per second')}
<h3>Latency at the 99th percentile, in ms. Less is better</h3>
{legend}{bars(last, 'p99', 'ms', 1)}
<h3>Most memory during a run, in MB. Less is better</h3>
{legend}{bars(last, 'mb', 'MB')}
<h3>Memory as requests go by, in MB</h3>
<p class="muted">JSON echo with 100 connections, {memory[-1][0][0]}. The dashed line is the measurement before.</p>
{lines(curves, 'Memory by requests', lambda name, x, y: f'{name}: {y:g} MB after {short(x)} requests', [(v, short(v)) for v in range(0, points(memory[-1][1], 'go')[-1][0] + 1, points(memory[-1][1], 'go')[-1][0] // 5)])}
<details><summary>All numbers of the last run</summary><div class="wide"><table><tr><th>Case</th><th>Server</th><th>req/s</th><th>µs per request</th><th>p50 ms</th><th>p99 ms</th><th>MB</th><th>Errors</th></tr>{full}</table></div></details>
<h3>Requests per second of swarm, run by run</h3>
<div class="wide"><table><tr><th>When</th><th>Commit</th><th>Threads</th>{"".join(f"<th>{n}</th>" for n in names)}</tr>{history}</table></div>

<h2 id="limits">Known limits</h2>
<p>What works, but not as far as one might think.</p>
<ul>{"".join(f"<li>{esc(x)}</li>" for x in limits)}</ul>

<h2 id="done">Done</h2>
<p>Everything that works.</p>
{checklist(done, True)}
</main>
</html>
'''
open(f'{root}/report.html', 'w').write(page)
print(f'report.html: {len(done)} done, {len(todo) + len(later)} open, {len(cases)} runs')
