#!/usr/bin/env python3
"""Compares the HTTP server of swarm with net/http of Go. Needs `swarm`, `go` and `bombardier`.

    bench/http/run.py                                     one thread each, on whatever core is free
    bench/http/run.py --threads 4 --server-cpus 0-3 --client-cpus 4-7

    bench/http/run.py --ramp 1000                         more and more connections, and then fewer until none is left
    bench/http/run.py --memory 1000000                    how much memory they take as requests go by

If both sides share a core, requests per second say how fast server and client are together.
The time the server spends on each request (us/req) does not depend on the client.
"""
import argparse, csv, datetime, json, os, signal, socket, statistics, subprocess, tempfile, time

here = os.path.dirname(os.path.abspath(__file__))
a = argparse.ArgumentParser()
a.add_argument('--threads', type=int, default=1)
a.add_argument('--server-cpus')
a.add_argument('--client-cpus')
a.add_argument('--seconds', type=float, default=2)
a.add_argument('--rounds', type=int, default=3)
a.add_argument('--only', help='names of cases, with commas')
a.add_argument('--memory', type=int, metavar='REQUESTS', help='shows the memory after every twentieth of so many requests instead')
a.add_argument('--ramp', type=int, metavar='CONNECTIONS', help='goes up to so many connections and down to none instead, and shows every second')
a.add_argument('--step', type=int, default=200, help='connections that come or go at once in a ramp')
a.add_argument('--every', type=int, default=3, help='seconds between the steps of a ramp')
a.add_argument('--save', action='store_true', help='adds the results to those in bench/http/results, which report.html shows')
a = a.parse_args()

BODY = json.dumps({'items': [{'id': i, 'name': f'item {i}', 'price': i * 1.5, 'tags': ['a', 'b']} for i in range(16)]})
CASES = {
    'text': ['-c', '100', '/'],
    'text, 1 connection': ['-c', '1', '/'],
    'text, 1000 connections': ['-c', '1000', '/'],
    'text, new connections': ['-c', '100', '-H', 'Connection: close', '/'],
    'route and JSON': ['-c', '100', '/users/ada'],
    f'JSON echo, {len(BODY)} bytes': ['-c', '100', '-m', 'POST', '-b', BODY, '/echo'],
}
on = lambda cpus: ['taskset', '-c', cpus] if cpus else []
folder = tempfile.mkdtemp()
built, asker = f'{folder}/server', f'{folder}/load'
subprocess.run(['go', 'build', '-o', built, '.'], cwd=f'{here}/go', check=True)
if a.ramp: subprocess.run(['go', 'build', '-o', asker, '.'], cwd=f'{here}/load', check=True)
SERVERS = {
    'swarm': (18201, ['swarm', 'run', f'--threads={a.threads}', f'{here}/server.swr'], {}),
    'go': (18202, [built], {'GOMAXPROCS': str(a.threads)}),
}
TICK = os.sysconf('SC_CLK_TCK')


def cpu(pid):
    fields = open(f'/proc/{pid}/stat').read().rsplit(')', 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / TICK


def peak(pid):
    return next(int(l.split()[1]) / 1024 for l in open(f'/proc/{pid}/status') if l.startswith('VmHWM'))


def now(pid):
    return next(int(l.split()[1]) / 1024 for l in open(f'/proc/{pid}/status') if l.startswith('VmRSS'))


def load(port, args, *much):
    *flags, path = args
    out = subprocess.run([*on(a.client_cpus), 'bombardier', *much, '-l', '-t', '10s', '-p', 'r', '-o', 'json', *flags, f'http://127.0.0.1:{port}{path}'],
                         check=True, capture_output=True, text=True).stdout
    return json.loads(out)['result']


class Server:
    def __init__(self, name):
        self.name = name

    def __enter__(self):
        port, command, env = SERVERS[self.name]
        self.p = subprocess.Popen([*on(a.server_cpus), *command], env={**os.environ, **env}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(200):
            try: socket.create_connection(('127.0.0.1', port)).close(); break
            except OSError: time.sleep(0.02)
        return port, self.p.pid

    def __exit__(self, *_):
        self.p.send_signal(signal.SIGKILL)
        self.p.wait()


def measure(name, args):
    with Server(name) as (port, pid):
        load(port, args, '-n', '3000')
        before = cpu(pid)
        r = load(port, args, '-d', f'{a.seconds}s')
        used = cpu(pid) - before
        bad = sum(r[k] for k in ('req1xx', 'req3xx', 'req4xx', 'req5xx', 'others'))
        lat = r['latency']['percentiles']
        return {'rps': r['req2xx'] / r['timeTakenSeconds'], 'us': used / r['req2xx'] * 1e6, 'p50': lat['50'] / 1000, 'p99': lat['99'] / 1000, 'mb': peak(pid), 'bad': bad}


def memory(args, total, step):
    """The memory of each server as the number of requests grows, as CSV."""
    rows = {}
    for name in SERVERS:
        with Server(name) as (port, pid):
            rows[name] = [now(pid)]
            for _ in range(total // step):
                load(port, args, '-n', str(step))
                rows[name].append(now(pid))
    save('memory.csv', ['server', 'requests', 'mb'], [[name, i * step, round(x, 1)] for name, all_ in rows.items() for i, x in enumerate(all_)])
    print('requests,' + ','.join(rows))
    for i, all_ in enumerate(zip(*rows.values())): print(f'{i * step},' + ','.join(f'{x:.1f}' for x in all_))


def save(file, head, rows):
    if not a.save: return
    path = f'{here}/results/{file}'
    os.makedirs(os.path.dirname(path), exist_ok=True)
    commit = subprocess.run(['git', 'rev-parse', '--short', 'HEAD'], cwd=here, capture_output=True, text=True).stdout.strip()
    new = not os.path.exists(path)
    with open(path, 'a', newline='') as f:
        w = csv.writer(f, lineterminator='\n')
        if new: w.writerow(['date', 'commit', 'threads', *head])
        w.writerows([datetime.datetime.now().isoformat(' ', 'minutes'), commit, a.threads, *r] for r in rows)


def ramp():
    out = []
    print(f'{"":6}{"second":>7}{"conns":>7}{"req/s":>8}{"us/req":>8}{"p50 ms":>9}{"p99 ms":>9}{"MB":>7}{"errors":>8}')
    for name in SERVERS:
        with Server(name) as (port, pid):
            used = cpu(pid)
            with subprocess.Popen([*on(a.client_cpus), asker, f'-address=127.0.0.1:{port}', '-path=/users/ada', f'-most={a.ramp}', f'-step={a.step}', f'-every={a.every}'], stdout=subprocess.PIPE, text=True) as p:
                for line in p.stdout:
                    second, conns, count, errors, p50, p99 = line.strip().split(',')
                    before, used, mb = used, cpu(pid), now(pid)
                    us = (used - before) / int(count) * 1e6 if int(count) > 500 else 0
                    out.append([name, second, conns, count, round(us, 1), p50, p99, round(mb, 1), errors])
                    print(f'{name:6}{second:>7}{conns:>7}{count:>8}{us:8.1f}{p50:>9}{p99:>9}{mb:7.1f}{errors:>8}', flush=True)
    save('ramp.csv', ['server', 'second', 'connections', 'rps', 'us', 'p50', 'p99', 'mb', 'errors'], out)


if a.ramp:
    ramp()
    raise SystemExit

if a.memory:
    case = a.only or next(c for c in CASES if c.startswith('JSON echo'))
    memory(CASES[case], a.memory, a.memory // 20)
    raise SystemExit

done = []
print(f'{"":26}{"":7}{"req/s":>9}{"us/req":>8}{"p50 ms":>9}{"p99 ms":>9}{"MB":>7}{"errors":>8}{"   req/s of each round"}')
for case, args in CASES.items():
    if a.only and case not in a.only.split(','): continue
    runs = {name: [] for name in SERVERS}
    for i in range(a.rounds):
        for name in list(SERVERS)[::-1 if i % 2 else 1]: runs[name].append(measure(name, args))
    for name, all_ in runs.items():
        m = {k: statistics.median(r[k] for r in all_) for k in all_[0]}
        print(f'{case if name == "swarm" else "":26}{name:7}{m["rps"]:9.0f}{m["us"]:8.1f}{m["p50"]:9.2f}{m["p99"]:9.2f}{m["mb"]:7.0f}{sum(r["bad"] for r in all_):8}   {" ".join(str(round(r["rps"])) for r in all_)}', flush=True)
        done.append([case, name, round(m['rps']), round(m['us'], 1), round(m['p50'], 2), round(m['p99'], 2), round(m['mb']), sum(r['bad'] for r in all_)])
save('cases.csv', ['case', 'server', 'rps', 'us', 'p50', 'p99', 'mb', 'errors'], done)
