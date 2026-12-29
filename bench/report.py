#!/usr/bin/env python3
"""Makes report.html: what is done and what is not, from context.md, and the results of bench/http/run.py --save."""
import csv, html, math, os, re, subprocess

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


def lines(series, about, tell, ticks, H=330, tells=None, is_log=False):
    """(name, class, [(x, y)]) for each line. `tell` says what a point is."""
    W, L, R, T, B = 860, 48, 130, 12, 34
    if tells: R = 24
    most = max(ticks[-1][0], max(x for _, _, p in series for x, _ in p))
    top = max(y for _, _, p in series for _, y in p)
    step = next(s for s in (n * 10 ** e for e in range(7) for n in (1, 2, 5)) if top / s <= (5 if H > 250 else 4))
    high = step * -int(-top // step)
    digits = math.ceil(math.log10(top)) if top > 1 else 1 # where each line is ten times the one below
    X, Y = (lambda v: L + (W - L - R) * v / most), (lambda v: H - B - (H - T - B) * (math.log10(max(v, 1)) / digits if is_log else v / high))
    ends = {}
    for i in sorted(range(len(series)), key=lambda i: -series[i][2][-1][1]): ends[i] = max(Y(series[i][2][-1][1]) + 4, max(ends.values(), default=0) + 17)
    out = [f'<svg class="lines" viewBox="0 0 {W} {H}" role="img" aria-label="{about}">']
    for v in ([10 ** i for i in range(digits + 1)] if is_log else range(0, high + 1, step)): out.append(f'<line class="grid" x1="{L}" x2="{W - R}" y1="{Y(v):.1f}" y2="{Y(v):.1f}"/><text x="{L - 8}" y="{Y(v) + 4:.1f}" text-anchor="end">{short(v)}</text>')
    for v, name in ticks: out.append(f'<text x="{X(v):.1f}" y="{H - B + 21}" text-anchor="middle">{name}</text>')
    for i, (name, kind, points) in enumerate(series):
        if tells: tell = tells[i]
        out.append(f'<polyline class="{kind}" points="{" ".join(f"{X(x):.1f},{Y(y):.1f}" for x, y in points)}"/>')
        out += [f'<circle class="{kind}" cx="{X(x):.1f}" cy="{Y(y):.1f}" r="7"><title>{tell(name, x, y)}</title></circle>' for x, y in points]
        out.append(f'<text class="name" x="{W - R + 10}" y="{ends[i]:.1f}">{name}</text>')
    return '\n'.join(out) + '</svg>'


SERVERS = {'terium': 'terium', 'go': 'Go', 'plug': 'Plug (Elixir)', 'axum': 'axum (Rust)'}
legend = '<p class="legend">' + ''.join(f'<span><i class="{key}"></i>{name}</span>' for key, name in SERVERS.items()) + '</p>'


def is_other(a, b):
    """Whether Tetramorium itself changed between two commits. If not, two runs only differ by chance."""
    return subprocess.run(['git', 'diff', '--quiet', a, b, '--', 'src', 'Cargo.lock'], cwd=root).returncode == 1


def ramp_charts():
    """Connections, and what they do to both servers, one chart below the other."""
    every = runs(table('ramp.csv'))
    (when, commit, threads), rows = every[-1]
    shape = lambda rows: [r['connections'] for r in rows if r['server'] == 'terium']
    # The run before, if it went up and down in the same way.
    before = [(k, r) for k, r in every[:-1] if shape(r) == shape(rows) and k[2] == threads][-1:]
    before = [b for b in before if is_other(b[0][1], commit)]
    seconds = max(int(r['second']) for r in rows)
    ticks = [(v, f'{v} s') for v in range(0, seconds + 1, 5)]
    most = max(int(r['connections']) for r in rows)

    def chart(title, key, unit, H=210):
        points = lambda rows, server: [(int(r['second']), float(r[key])) for r in rows if r['server'] == server and (key == 'mb' or int(r['connections']))]
        series = [(f'Tetramorium at {k[1]}', 'old', points(old, 'terium')) for k, old in before] + [(name, server, points(rows, server)) for server, name in SERVERS.items() if points(rows, server)]
        if key == 'connections': series = [('both', 'plain', [(int(r['second']), int(r['connections'])) for r in rows if r['server'] == 'terium'])]
        # Names at the end of lines that nearly meet would cover each other, so the legend has them.
        named = [('', kind, points) for _, kind, points in series]
        words = dict((kind, name) for name, kind, _ in series)
        tell = lambda kind: lambda _, x, y: f'{words[kind]}, second {x}: {y:,g} {unit}'
        return f'<h3>{title}</h3>' + lines(named, title, None, ticks, H, [tell(kind) for _, kind, _ in series], key == 'p99')

    return f'''<h3 class="big">From 0 to {most:,} connections and back</h3>
<p class="muted">Route and JSON, {when}, commit <code>{commit}</code>, {threads} thread{"s" if threads != "1" else ""} each. Every connection asks again as soon as it has its answer.{f" The dashed line is Tetramorium at <code>{before[0][0][1]}</code>." if before else ""}</p>
{legend}
{chart("Connections", "connections", "connections", 150)}
{chart("Time the server spends on a request, in µs. Less is better", "us", "µs")}
{chart("Requests per second. More is better", "rps", "requests")}
{chart("Latency at the 99th percentile, in ms. Less is better, and each line is ten times the one below", "p99", "ms")}
{chart("Memory, in MB. Less is better", "mb", "MB")}
<p class="muted">This is what the program holds, not what it uses. The allocator that Tetramorium and axum have in common (glibc) keeps what was freed for the next time. Go gives memory back bit by bit, and Tetramorium all at once, after a second with little to do.</p>'''


cases = runs(table('cases.csv'))
(when, commit, threads), last = cases[-1]
value = lambda rows, case, server, key: next((float(r[key]) for r in rows if r['case'] == case and r['server'] == server), None)

memory = runs(table('memory.csv'))
points = lambda rows, server: [(int(r['requests']), float(r['mb'])) for r in rows if r['server'] == server]
curves = [(f'{name.split()[0]} {p[-1][1]:.0f} MB', server, p) for server, name in SERVERS.items() if (p := points(memory[-1][1], server))]
old = [m for m in memory[:-1] if is_other(m[0][1], memory[-1][0][1])][-1:] if len(memory) > 1 and is_other(memory[-2][0][1], memory[-1][0][1]) else []
curves = [(f'Tetramorium at {k[1]}', 'old', points(m, 'terium')) for k, m in old] + curves
requests = curves[-1][2][-1][0]

names = list(dict.fromkeys(r['case'] for r in last))
history = ''.join(f'<tr><td>{d}</td><td><code>{c}</code></td><td>{t}</td>' + ''.join('<td>' + (f'{v:,.0f}' if (v := value(rows, n, 'terium', 'rps')) else '') + '</td>' for n in names) + '</tr>' for (d, c, t), rows in reversed(cases))
full = ''.join(f'<tr><td>{r["case"]}</td><td>{r["server"]}</td><td>{int(r["rps"]):,}</td><td>{r["us"]}</td><td>{r["p50"]}</td><td>{r["p99"]}</td><td>{r["mb"]}</td><td>{r["errors"]}</td></tr>' for r in last)


def compared():
    """How much time Tetramorium needs for a request, if another server needs 1."""
    rivals = [k for k in SERVERS if k != 'terium' and value(last, names[0], k, 'us')]
    cell = lambda x: f'<td class="{"good" if x < 0.9 else "bad" if x > 1.1 else ""}">{x:.2f}</td>'
    rows = ''.join(f'<tr><td>{n}</td>' + ''.join(cell(value(last, n, 'terium', 'us') / value(last, n, k, 'us')) for k in rivals) + '</tr>' for n in names)
    return '<div class="wide"><table><tr><th>Time of Tetramorium, if the other needs 1</th>' + ''.join(f'<th>{SERVERS[k]}</th>' for k in rivals) + f'</tr>{rows}</table></div>'


def websockets():
    """How many of them are held, and what they take, from bench/websocket/run.py --save."""
    everyone = list(csv.DictReader(read('bench/websocket/results.csv').splitlines()))
    rows = [r for r in everyone if r['server'] == 'terium']
    line = lambda key: [(int(r['connections']), float(r[key])) for r in rows]
    most, last = int(rows[-1]['connections']), rows[-1]
    each = float(last['memory_mb']) * 1000 / most
    timed = list(csv.DictReader(read('bench/websocket/latency.csv').splitlines()))
    slow = [r for r in timed if r['server'] == 'terium']
    tenth = [r for r in slow if int(r['senders']) * 10 == int(r['connections'])]
    fixed = list({r['connections']: r for r in slow if r['senders'] == '1000'}.values())
    pick = lambda rows, key: [(int(r['connections']), int(r[key])) for r in rows]
    late = [('p99, a tenth sends', 'terium', pick(tenth, 'p99')), ('p50, a tenth sends', 'go', pick(tenth, 'p50')), ('p99, 1,000 send', 'plain', pick(fixed, 'p99'))]
    far = int(tenth[-1]['connections'])
    names = {'terium': 'terium', 'plug': 'Bandit (Elixir)', 'plug-small': 'Bandit, saving memory'}
    of = lambda all_, who: [r for r in all_ if r['server'] == who]
    ends = [(name, {'plug-small': 'go'}.get(who, who), pick_mb) for who, name in names.items() if (pick_mb := [(int(r['connections']), float(r['memory_mb'])) for r in of(everyone, who)])]
    cells = lambda who, n: next(('<td>{p50} / {p99} ms</td><td>{server_cpu} %</td><td>{memory_mb} MB</td>'.format(**r) for r in of(timed, who) if int(r['connections']) == n and int(r['senders']) * 10 == n), '<td colspan="3">out of memory</td>')
    against = ''.join(f'<tr><td>{n:,}</td>' + ''.join(cells(who, n) for who in names) + '</tr>' for n in sorted({int(r['connections']) for r in timed}))
    series = [('with the system', 'plain', line('memory_mb')), ('the program', 'terium', line('program_mb'))]
    return f'''<h2 id="websockets">WebSockets held at once</h2>
<p>One core and 1 GB for the server, {rows[0]['date']}. The client is written in Tetramorium too, and shares that core.</p>
<h3>{most:,} connections, with {each:.1f} KB for each</h3>
<p class="muted">Behind every one is a server of the program that sends back what it gets, and all of them said something after every {int(rows[0]['connections']):,}. With {int(rows[0]['connections']):,} more, the system stopped the server, as its memory was full. About half of the memory is what Linux itself keeps for a connection.</p>
<h3>Memory by connections, in MB</h3>
{lines(series, 'Memory by connections', lambda name, x, y: f'{name}: {y:,.0f} MB for {x:,} connections', [(v, short(v)) for v in range(0, most + 1, 20_000)])}
<p class="muted">A text from every one of the {most:,} connections and back took {float(last['echo_ms']) / 1000:.1f} s for all of them together, and {float(last['new_per_s']):,.0f} new ones came per second.</p>
<h3>Time for a text to the server and back, by connections, in ms. Less is better</h3>
<p class="muted">Every sender sends one text a second, {slow[0]['date']}. A tenth of all connections means more texts as there are more of them. With 1,000 senders only the number of silent connections grows.</p>
{lines(late, 'Latency by connections', lambda name, x, y: f'{name}: {y} ms with {x:,} connections', [(v, short(v)) for v in range(0, far + 1, 20_000)])}
<h3>Against Elixir: memory by connections, in MB, until 1 GB is full</h3>
<p class="muted">The same client and the same limits, with <code>Bandit</code> on Erlang/OTP 27 with one scheduler. It gives back the memory of a process after 15 s of silence, and where it saves memory, after 0.5 s.</p>
<p class="legend">{''.join(f'<span><i class="{kind}"></i>{name}</span>' for name, kind, _ in ends)}</p>
{lines([('', kind, p) for _, kind, p in ends], 'Memory of Tetramorium and Elixir', None, [(v, short(v)) for v in range(0, most + 1, 20_000)], tells=[lambda _, x, y, name=name: f'{name}: {y:,.0f} MB for {x:,} connections' for name, _, _ in ends])}
<h3>Against Elixir: p50 and p99, CPU and memory, where a tenth sends every second</h3>
<div class="wide"><table><tr><th>Connections</th>{''.join(f'<th colspan="3">{name}</th>' for name in names.values())}</tr>{against}</table></div>'''


def more_cores():
    """Two versions of Tetramorium with 1, 2 and 4 threads, from bench/cores/run.py --save."""
    rows = list(csv.DictReader(read('bench/cores/results.csv').splitlines()))
    of = {(r['case'], r['version'], r['threads']): r for r in rows}
    cases, versions, threads = (list(dict.fromkeys(r[k] for r in rows)) for k in ('case', 'version', 'threads'))
    def row(case, version):
        speeds = [float(of[case, version, t]['per_s']) for t in threads]
        gain = speeds[-1] / speeds[0]
        last = of[case, version, threads[-1]]
        return f'<tr><td>{case}, {version}</td>' + ''.join(f'<td>{v:,.0f}</td>' for v in speeds) + f'<td class="{"good" if gain > 2 else "bad" if gain < 1 else ""}">{gain:.1f}</td><td>{last["cpu_us"]}</td><td>{last["p99_us"]}</td></tr>'
    return f'''<h2 id="cores">What more cores bring</h2>
<p>With one lock for everything, then with a queue for every thread and a lock for every actor, and then with starts and ends that no longer stop the other threads. The client has other cores. Eight that cast to one server vary between 2 and 7 million with 4 threads, in every version.</p>
<div class="wide"><table><tr><th>In a second, with threads:</th>{''.join(f'<th>{t}</th>' for t in threads)}<th>{threads[-1]} against 1</th><th>CPU µs each, with {threads[-1]}</th><th>p99 µs, with {threads[-1]}</th></tr>{''.join(row(c, v) for c in cases for v in versions)}</table></div>'''


def languages():
    """Servers with 2 cores and 1 GB, from bench/languages/run.py --save."""
    speed, held = (list(csv.DictReader(read(f'bench/languages/{f}.csv').splitlines())) for f in ('speed', 'hold'))
    names = {'terium': 'terium', 'go': 'Go', 'axum': 'Rust, axum', 'axum-small': 'axum, small buffers', 'plug': 'Elixir, Bandit', 'plug-small': 'Bandit, saves memory', 'go-small': 'Go, small buffers'}
    main = ['terium', 'go', 'axum', 'axum-small', 'plug']
    of = {(r['case'], r['server']): r for r in speed}
    cell = lambda r: f'<td>{float(r["per_s"]):,.0f}</td><td>{float(r["p99_us"]) / 1000:.1f}</td>' if r else '<td></td><td></td>'
    fast = ''.join(f'<tr><td>{c}</td>' + ''.join(cell(of.get((c, s))) for s in main) + '</tr>' for c in dict.fromkeys(r['case'] for r in speed))
    hold = ''.join(f'<tr><td>{names[r["server"]]}</td><td>{int(r["connections"]):,}</td><td>{r["kb_each"] or "-"}</td></tr>' for r in sorted(held, key=lambda r: -int(r['connections'])))
    return f'''<h2 id="languages">Against others, with 2 cores and 1 GB</h2>
<p>Answers in a second, and p99 in ms, at the median of three rounds. The client has other cores, and was the limit for new connections. Rounds differ by up to 20 %, so less than that says nothing. axum reads into 128 KB for each WebSocket unless told otherwise.</p>
<div class="wide"><table><tr><th>Case</th>{''.join(f'<th colspan="2">{names[s]}</th>' for s in main)}</tr>{fast}</table></div>
<p>WebSockets held at once, in steps of 10,000, until 1 GB was full. All send a text at the same time after each step.</p>
<div class="wide"><table><tr><th>Server</th><th>Connections</th><th>KB each</th></tr>{hold}</table></div>'''


total = len(done) + len(todo) + len(later)
state = subprocess.run(['git', 'log', '-1', '--format=%h, %cs'], cwd=root, capture_output=True, text=True).stdout.strip()

page = f'''<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>terium: progress and benchmarks</title>
<style>
:root {{ color-scheme: light dark; --page: #fcfcfb; --panel: #f4f4f1; --edge: #dcdbd4; --text: #1d1f23; --muted: #5c5f66; --terium: #64906c; --go: #0093bd; --axum: #b5451f; --plug: #7a4fa8; --old: #9a9ca1; --good: #41714b; }}
@media (prefers-color-scheme: dark) {{ :root {{ --page: #1a1c20; --panel: #212429; --edge: #373b42; --text: #e8eaed; --muted: #a9adb5; --terium: #a3c4a4; --go: #1fb4de; --axum: #e58a61; --plug: #8f62cc; --old: #7d828b; --good: #a3c4a4; }} }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; background: var(--page); color: var(--text); font: 16px/1.55 system-ui, sans-serif; }}
main {{ max-width: 940px; margin: 0 auto; padding: 40px 24px 80px; }}
h1 {{ font-size: 28px; margin: 0; }} h2 {{ font-size: 21px; margin: 56px 0 4px; }} h3 {{ font-size: 16px; margin: 32px 0 8px; }} h3.big {{ font-size: 18px; margin: 44px 0 4px; }}
p {{ margin: 4px 0; }} .muted, h2 + p {{ color: var(--muted); }}
code {{ font: .9em ui-monospace, Menlo, Consolas, monospace; }}
nav {{ display: flex; flex-wrap: wrap; gap: 4px 20px; margin: 16px 0 0; }} a {{ color: var(--good); }}
progress {{ width: 100%; height: 10px; margin: 24px 0 4px; accent-color: var(--good); }}
.checks {{ list-style: none; padding: 0; margin: 12px 0 0; }}
.checks li {{ display: flex; gap: 12px; padding: 9px 0; border-top: 1px solid var(--edge); }}
.checks b {{ font-weight: 600; }} .checks p {{ color: var(--muted); font-size: 15px; margin: 0; }}
.box {{ flex: none; width: 18px; height: 18px; margin-top: 3px; border: 1.5px solid var(--old); border-radius: 4px; }}
.done .box {{ border-color: var(--good); }} .box svg {{ display: block; fill: none; stroke: var(--good); stroke-width: 2; }}
.legend {{ display: flex; align-items: center; gap: 6px; color: var(--muted); font-size: 14px; }} .legend i {{ width: 12px; height: 12px; border-radius: 3px; }} .legend span {{ display: flex; align-items: center; gap: 6px; margin-right: 14px; }}
i.terium {{ background: var(--terium); }} i.go {{ background: var(--go); }} i.axum {{ background: var(--axum); }} i.plug {{ background: var(--plug); }}
.case {{ display: grid; grid-template-columns: 190px 1fr; gap: 12px; align-items: center; padding: 7px 0; font-size: 15px; }}
.bar {{ display: flex; align-items: center; gap: 8px; height: 18px; margin: 2px 0; padding-right: 70px; }} .bar i {{ height: 14px; border-radius: 0 4px 4px 0; }} .bar span {{ font-size: 13px; color: var(--muted); margin-right: -70px; }}
.lines {{ display: block; width: 100%; height: auto; font-size: 13px; fill: var(--muted); }} .grid {{ stroke: var(--edge); }} .name {{ fill: var(--text); }}
polyline {{ fill: none; stroke-width: 2; stroke-linejoin: round; }} polyline.terium {{ stroke: var(--terium); }} polyline.go {{ stroke: var(--go); }} polyline.axum {{ stroke: var(--axum); }} polyline.plug {{ stroke: var(--plug); }} polyline.plain {{ stroke: var(--muted); }} polyline.old {{ stroke: var(--old); stroke-dasharray: 5 4; }}
circle {{ fill: transparent; }} circle.terium:hover {{ fill: var(--terium); }} circle.go:hover {{ fill: var(--go); }} circle.axum:hover {{ fill: var(--axum); }} circle.plug:hover {{ fill: var(--plug); }} circle.old:hover, circle.plain:hover {{ fill: var(--old); }}
.wide {{ overflow-x: auto; }} table {{ border-collapse: collapse; font-size: 14px; width: 100%; font-variant-numeric: tabular-nums; }}
th, td {{ text-align: right; padding: 6px 10px; border-top: 1px solid var(--edge); }} th {{ font-weight: 600; border: 0; vertical-align: bottom; }} th:first-child, td:first-child {{ text-align: left; padding-left: 0; }}
.good {{ color: var(--good); font-weight: 600; }} .bad {{ color: var(--axum); font-weight: 600; }}
details {{ margin-top: 16px; }} summary {{ cursor: pointer; color: var(--muted); }}
@media (max-width: 600px) {{ .case {{ grid-template-columns: 1fr; gap: 2px; }} }}
</style>
<main>
<h1>terium: progress and benchmarks</h1>
<p class="muted">As of {state}. {tests} tests.</p>
<nav><a href="#next">Not done yet</a><a href="#bench">Benchmarks</a><a href="#websockets">WebSockets</a><a href="#cores">Cores</a><a href="#languages">Languages</a><a href="#limits">Known limits</a><a href="#done">Done</a></nav>
<progress max="{total}" value="{len(done)}"></progress>
<p>{len(done)} done, {len(todo)} to come, {len(later)} for later</p>

<h2 id="next">Not done yet</h2>
<p>What comes next, and what waits.</p>
{checklist(todo, False)}
<h3>Later</h3>
{checklist(later, False)}

<h2 id="bench">HTTP server against Go, Elixir and Rust</h2>
<p>The same three routes in Tetramorium, in Go's <code>net/http</code>, in Elixir with <code>Plug</code> on <code>Bandit</code>, and in Rust with <code>axum</code>. {when}, commit <code>{commit}</code>, {threads} thread{"s" if threads != "1" else ""} each.</p>
{compared()}
<p class="muted">Green is less, red is more. Runs differ by about 10 %, so what is closer to 1 counts as the same.</p>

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
<p class="muted">JSON echo with 100 connections, {memory[-1][0][0]}.{f" The dashed line is Tetramorium at <code>{old[0][0][1]}</code>." if old else ""}</p>
{lines(curves, 'Memory by requests', lambda name, x, y: f'{name}: {y:g} MB after {short(x)} requests', [(v, short(v)) for v in range(0, requests + 1, requests // 5)])}
<details><summary>All numbers of the last run</summary><div class="wide"><table><tr><th>Case</th><th>Server</th><th>req/s</th><th>µs per request</th><th>p50 ms</th><th>p99 ms</th><th>MB</th><th>Errors</th></tr>{full}</table></div></details>
<h3>Requests per second of Tetramorium, run by run</h3>
<div class="wide"><table><tr><th>When</th><th>Commit</th><th>Threads</th>{"".join(f"<th>{n}</th>" for n in names)}</tr>{history}</table></div>

{websockets()}

{more_cores()}

{languages()}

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
