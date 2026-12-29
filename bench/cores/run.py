#!/usr/bin/env python3
"""What more cores bring: messages between actors, starts and ends, echoes over WebSockets and HTTP, with 1, 2 and 4
threads. Needs `terium`, `go` and `bombardier`. The client has cores of its own.

    bench/cores/run.py                                 the `terium` in PATH
    bench/cores/run.py old=path/to/terium new=terium     several, one after the other in every round
    bench/cores/run.py --save ...                      writes bench/cores/results.csv, which report.html shows
"""
import argparse, csv, json, os, re, signal, statistics, subprocess, tempfile, time

here = os.path.dirname(os.path.abspath(__file__))
a = argparse.ArgumentParser()
a.add_argument('versions', nargs='*', default=['terium=terium'])
a.add_argument('--threads', default='1,2,4')
a.add_argument('--client-cpus', default='4,5,10,11')
a.add_argument('--seconds', type=int, default=2)
a.add_argument('--rounds', type=int, default=3)
a.add_argument('--save', action='store_true')
a = a.parse_args()
versions = dict(v.split('=', 1) for v in a.versions)
load = tempfile.mkdtemp() + '/load'
subprocess.run(['go', 'build', '-o', load, '.'], cwd=f'{here}/../websocket/load', check=True)
TICK = os.sysconf('SC_CLK_TCK')
found = {}


def cpu(pid):
    fields = open(f'/proc/{pid}/stat').read().rsplit(')', 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / TICK


def cores(threads): return f'0-{threads - 1}' if threads > 1 else '0'


def note(name, threads, case, **what): found.setdefault((name, threads, case), []).append(what)


def websocket(port, count):
    seconds = a.seconds + 1 # with one to get warm
    out = subprocess.run(['taskset', '-c', a.client_cpus, load, '-c', str(count), '-d', f'{a.seconds}s', f'127.0.0.1:{port}'], capture_output=True, text=True, check=True).stdout.split()
    assert out[3] == '0', out
    return float(out[0]), float(out[2]), seconds


def http(port, count):
    out = subprocess.run(['taskset', '-c', a.client_cpus, 'bombardier', '-c', str(count), '-d', f'{a.seconds}s', '-l', '-p', 'r', '-o', 'json', f'http://127.0.0.1:{port}/users/ada'], capture_output=True, text=True, check=True).stdout
    r = json.loads(out)['result']
    assert r['req4xx'] + r['req5xx'] + r['others'] == 0, r
    return r['rps']['mean'], r['latency']['percentiles']['99'], a.seconds


for _ in range(a.rounds):
    for threads in map(int, a.threads.split(',')):
        for name, terium in versions.items():
            start = lambda file, **more: subprocess.Popen(['taskset', '-c', cores(threads), terium, 'run', f'--threads={threads}', f'{here}/../{file}'], text=True, **more)
            for line in ''.join(start(f, stdout=subprocess.PIPE).communicate()[0] for f in ('messages.terium', 'starts.terium')).splitlines():
                m = re.match(r'(.+?) +(\d+) k/s', line)
                note(name, threads, m[1], per_s=int(m[2]) * 1000)
            for file, port, asks in ('websocket/server.terium', 18210, [('WebSocket, 100 connections', websocket, 100), ('WebSocket, 1000 connections', websocket, 1000)]), ('http/server.terium', 18201, [('HTTP and JSON, 100 connections', http, 100)]):
                server = start(file, stdout=subprocess.DEVNULL)
                time.sleep(0.6)
                for case, ask, count in asks:
                    before = cpu(server.pid)
                    per_s, p99, seconds = ask(port, count)
                    note(name, threads, case, per_s=per_s, p99=p99, us=(cpu(server.pid) - before) * 1e6 / (per_s * seconds))
                server.send_signal(signal.SIGKILL)
                server.wait()

rows = []
for (name, threads, case), all_ in found.items():
    middle = lambda key: round(statistics.median(x[key] for x in all_), 1) if key in all_[0] else ''
    rows.append({'version': name, 'threads': threads, 'case': case, 'per_s': middle('per_s'), 'p99_us': middle('p99'), 'cpu_us': middle('us')})
cases = list(dict.fromkeys(r['case'] for r in rows))
rows.sort(key=lambda r: (cases.index(r['case']), r['threads']))
for r in rows: print(f"{r['case']:32}{r['threads']:3} threads  {r['version']:8}{r['per_s']:13,.0f}/s   p99 {r['p99_us'] or '-':>8} µs   cpu {r['cpu_us'] or '-':>5} µs each")
if a.save:
    with open(f'{here}/results.csv', 'w', newline='') as f:
        out = csv.DictWriter(f, rows[0], lineterminator='\n')
        out.writeheader()
        out.writerows(rows)
