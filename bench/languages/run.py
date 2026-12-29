#!/usr/bin/env python3
"""terium, Go (net/http, gorilla/websocket), Rust (axum) and Elixir (Plug on Bandit) as servers with
2 cores and 1 GB each. Needs `terium`, `go`, `cargo`, `mix`, `bombardier` and systemd.

    bench/languages/run.py               how fast they answer
    bench/languages/run.py --hold        how many WebSockets they hold until something ends it
    --save                               writes speed.csv or hold.csv in bench/languages, which report.html shows

The client has four other cores. All that a server uses counts, also what Linux needs for it. While it
holds connections, all of them send a text at once after each step, and the texts that wait then take
150 to 240 MB for a moment: that is what ends it, before the connections alone would.
"""
import argparse, csv, glob, json, os, resource, signal, socket, statistics, subprocess, tempfile, time, urllib.request

here = os.path.dirname(os.path.abspath(__file__))
bench = os.path.dirname(here)
a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
a.add_argument('--hold', action='store_true')
a.add_argument('--cores', type=int, default=2)
a.add_argument('--memory', default='1G')
a.add_argument('--client-cpus', default='2-5')
a.add_argument('--seconds', type=int, default=2)
a.add_argument('--rounds', type=int, default=3)
a.add_argument('--most', type=int, default=400_000)
a.add_argument('--step', type=int, default=10_000)
a.add_argument('--only', help='names of servers, with commas')
a.add_argument('--also', metavar='PATH', help='another version of Tetramorium to compare with, which is not saved')
a.add_argument('--save', action='store_true')
a = a.parse_args()
hard = resource.getrlimit(resource.RLIMIT_NOFILE)[1]
resource.setrlimit(resource.RLIMIT_NOFILE, (hard, hard))

folder = tempfile.mkdtemp()
go, load = f'{folder}/server', f'{folder}/load'
subprocess.run(['go', 'build', '-o', go, '.'], cwd=f'{bench}/http/go', check=True)
subprocess.run(['go', 'build', '-o', load, '.'], cwd=f'{bench}/websocket/load', check=True)
subprocess.run(['cargo', 'build', '--release', '--quiet'], cwd=f'{bench}/http/axum', check=True)
about = 'IO.puts(:code.lib_dir(:elixir)); IO.puts(:erlang.system_info(:otp_release)); IO.puts(:erlang.system_info(:emu_flavor))'
lib, otp, flavor = subprocess.run(['elixir', '-e', about], capture_output=True, text=True, check=True).stdout.split()
if flavor != 'jit': raise SystemExit('this Erlang was built without its JIT. Put another one first in PATH')
plug = f'{bench}/http/plug/_build/otp-{otp}'
subprocess.run('mix deps.get --only prod && mix compile', shell=True, cwd=f'{bench}/http/plug', env={**os.environ, 'MIX_ENV': 'prod', 'MIX_BUILD_PATH': plug}, check=True, stdout=subprocess.DEVNULL)
# Without `+Q` it has room for 65,536 connections, and its threads would look for work before they sleep.
sleepy = [w for kind in ('', 'dcpu', 'dio') for w in (f'+sbwt{kind}', 'none')]
beam = ['erl', '-noshell', '+S', f'{a.cores}:{a.cores}', '+Q', '524288', *sleepy, '-pa', *glob.glob(f'{plug}/lib/*/ebin'), *glob.glob(f'{lib}/../*/ebin'), '-eval', '{ok, _} = application:ensure_all_started(plug_server)']
terium = ['terium', 'run', f'--threads={a.cores}']
axum = [f'{bench}/http/axum/target/release/axum-server']
GO, RUST = {'GOMAXPROCS': str(a.cores)}, {'THREADS': str(a.cores)}

HTTP = {
    'terium': (18201, [*terium, f'{bench}/http/server.terium'], {}),
    'go': (18202, [go], GO),
    'axum': (18203, axum, RUST),
    'plug': (18204, beam, {}),
}
SOCKETS = {
    'terium': (18210, [*terium, f'{bench}/websocket/server.terium'], {}),
    'go': (18210, [go], {**GO, 'WEBSOCKETS': 'usual'}),
    'axum': (18210, axum, {**RUST, 'WEBSOCKETS': 'usual'}),
    'plug': (18210, beam, {'WEBSOCKETS': '15000'}),
}
if a.also:
    for servers in HTTP, SOCKETS:
        port, command, env = servers['terium']
        servers['other'] = (port, [a.also, *command[1:]], env)
# The same with less memory for silent connections. The rest of the 1 GB is for what Linux needs.
SMALL = {
    'go-small': (18210, [go], {**GO, 'WEBSOCKETS': 'small', 'GOMEMLIMIT': '700MiB'}),
    'axum-small': (18210, axum, {**RUST, 'WEBSOCKETS': 'small'}),
    'plug-small': (18210, beam, {'WEBSOCKETS': '500'}),
}


class Limited:
    """A program with some cores and some memory, and a cgroup that knows what it used."""
    count = 0

    def __init__(self, command, cpus, memory, env={}, **more):
        Limited.count += 1
        unit = f'terium-languages-{os.getpid()}-{Limited.count}'
        self.p = subprocess.Popen(['systemd-run', '--user', '--scope', '-q', f'--unit={unit}', '-p', f'MemoryMax={memory}', '-p', 'MemorySwapMax=0', 'taskset', '-c', cpus, *command],
                                  env={**os.environ, **env}, text=True, **{'stdout': subprocess.DEVNULL, 'stderr': subprocess.DEVNULL, **more})
        for _ in range(100):
            group = subprocess.run(['systemctl', '--user', 'show', '-p', 'ControlGroup', '--value', f'{unit}.scope'], capture_output=True, text=True).stdout.strip()
            if group: break
            time.sleep(0.05)
        else: raise SystemExit('systemd gives no cgroup')
        self.at = f'/sys/fs/cgroup{group}'

    def __enter__(self): return self

    def __exit__(self, *_):
        if self.p.poll() is None: self.p.send_signal(signal.SIGKILL)
        self.p.wait()

    def is_there(self): return self.p.poll() is None and os.path.exists(self.at)
    def cpu(self): return int(open(f'{self.at}/cpu.stat').readline().split()[1])
    def mb(self, what='current'): return int(open(f'{self.at}/memory.{what}').read()) / 1e6


def serve(port, command, env):
    s = Limited(command, f'0-{a.cores - 1}' if a.cores > 1 else '0', a.memory, env)
    for _ in range(500):
        try: socket.create_connection(('127.0.0.1', port)).close(); break
        except OSError: time.sleep(0.02)
    else: raise SystemExit(f'nobody listens at {port}')
    return s


def save(name, rows):
    if not a.save: return
    with open(f'{here}/{name}', 'w', newline='') as f:
        out = csv.DictWriter(f, rows[0], lineterminator='\n')
        out.writeheader()
        out.writerows(r for r in rows if r['server'] != 'other')


def chosen(servers): return {n: s for n, s in servers.items() if not a.only or n in a.only.split(',')}


def hold():
    rows = []
    for name, s in chosen({**SOCKETS, **SMALL}).items():
        with serve(*s) as server:
            time.sleep(1)
            empty, last, why = server.mb(), None, 'enough'
            with Limited(['terium', 'run', '--threads=4', f'{bench}/websocket/client.terium', str(a.most), str(a.step)], a.client_cpus, '3G', stdout=subprocess.PIPE) as client:
                for line in client.p.stdout:
                    words = line.split()
                    if len(words) != 3 or not all(w.isdigit() for w in words):
                        why = line.strip()
                        break
                    if not server.is_there(): break
                    last = {'server': name, 'connections': int(words[0]), 'mb': round(server.mb()), 'kb_each': round((server.mb() - empty) * 1000 / int(words[0]), 1), 'new_per_s': round(a.step / int(words[1]) * 1000), 'echo_ms': int(words[2])}
                    print('  ', last, flush=True)
                time.sleep(0.5)
                if server.p.poll() is not None: why = f'out of memory ({server.p.returncode})' if server.p.returncode == -9 else f'the server ended with {server.p.returncode}'
                elif client.p.poll() not in (None, 0): why = f'the CLIENT ended with {client.p.returncode}'
            rows.append({**(last or {'server': name, 'connections': 0}), 'why': why})
            print(name, rows[-1], flush=True)
    save('hold.csv', rows)


BODY = json.dumps({'items': [{'id': i, 'name': f'item {i}', 'price': i * 1.5, 'tags': ['a', 'b']} for i in range(16)]})
CASES = {
    'text': ['-c', '100', '/'],
    'route and JSON': ['-c', '100', '/users/ada'],
    'route and JSON, 1000 connections': ['-c', '1000', '/users/ada'],
    f'JSON echo, {len(BODY)} bytes': ['-c', '100', '-m', 'POST', '-b', BODY, '/echo'],
    'text, new connections': ['-c', '100', '-H', 'Connection: close', '/'],
    'route and JSON, 20000 a second': ['-c', '100', '-r', '20000', '/users/ada'],
}


def http(server, port, args):
    def run(much):
        *flags, path = args
        out = subprocess.run(['taskset', '-c', a.client_cpus, 'bombardier', *much, '-l', '-t', '10s', '-p', 'r', '-o', 'json', *flags, f'http://127.0.0.1:{port}{path}'], check=True, capture_output=True, text=True).stdout
        return json.loads(out)['result']
    run(['-n', '20000'])
    before = server.cpu()
    r = run(['-d', f'{a.seconds}s'])
    lat = r['latency']['percentiles']
    return {'per_s': r['req2xx'] / r['timeTakenSeconds'], 'cpu_us': (server.cpu() - before) / r['req2xx'], 'p50_us': lat['50'], 'p99_us': lat['99'], 'errors': sum(r[k] for k in ('req1xx', 'req3xx', 'req4xx', 'req5xx', 'others'))}


def echo(server, port, count):
    before = server.cpu()
    out = subprocess.run(['taskset', '-c', a.client_cpus, load, '-c', str(count), '-d', f'{a.seconds}s', f'127.0.0.1:{port}'], capture_output=True, text=True, check=True).stdout.split()
    # It gets warm for a second, which also takes CPU.
    return {'per_s': float(out[0]), 'cpu_us': (server.cpu() - before) / (float(out[0]) * (a.seconds + 1)), 'p50_us': float(out[1]), 'p99_us': float(out[2]), 'errors': int(out[3])}


def compare():
    """Every server has to give the same answers, or the numbers mean nothing."""
    def answer(port, path, body=None):
        with urllib.request.urlopen(urllib.request.Request(f'http://127.0.0.1:{port}{path}', data=body, headers={'content-type': ''})) as r:
            text = r.read().decode()
            return r.status, r.headers['content-type'].split(';')[0], json.loads(text) if path != '/' else text
    want = [(200, 'text/plain', 'hello'), (200, 'application/json', {'name': 'ada', 'age': 3}), (200, 'application/json', json.loads(BODY))]
    for name, s in HTTP.items():
        with serve(*s):
            got = [answer(s[0], '/'), answer(s[0], '/users/ada'), answer(s[0], '/echo', BODY.encode())]
            if got != want: raise SystemExit(f'{name} answers something else: {got}')


def speed():
    compare()
    runs = {}
    cases = [(c, HTTP, http, args) for c, args in CASES.items()] + [(f'WebSocket echo, {n} connections', {**SOCKETS, **SMALL}, echo, n) for n in (100, 1000)]
    for i in range(a.rounds):
        for case, servers, ask, args in cases:
            for name, s in list(chosen(servers).items())[::-1 if i % 2 else 1]:
                with serve(*s) as server:
                    time.sleep(0.3)
                    found = ask(server, s[0], args)
                    runs.setdefault((case, name), []).append({**found, 'mb': server.mb('peak')})
        print(f'round {i + 1} is done', flush=True)
    rows = []
    for case, servers, *_ in cases:
        for name in chosen(servers):
            all_ = runs[case, name]
            r = {'case': case, 'server': name, **{k: round(statistics.median(x[k] for x in all_), 1) for k in all_[0]}}
            r['errors'] = sum(x['errors'] for x in all_)
            rows.append(r)
            print(f"{case:34}{name:11}{r['per_s']:10,.0f}/s  cpu {r['cpu_us']:6.1f} µs  p50 {r['p50_us']:8,.0f}  p99 {r['p99_us']:8,.0f} µs  {r['mb']:5.0f} MB  errors {r['errors']}   {' '.join(str(round(x['per_s'] / 1000)) for x in all_)}", flush=True)
    save('speed.csv', rows)


hold() if a.hold else speed()
