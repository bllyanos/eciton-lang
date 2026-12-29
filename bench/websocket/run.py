#!/usr/bin/env python3
"""How many WebSockets the server of Tetramorium holds at once, or Bandit, which is Elixir. Needs `terium`,
systemd, and `mix` for Elixir.

    bench/websocket/run.py                    one core and 1 GB for the server, until it can hold no more
    bench/websocket/run.py --most 50000 --step 5000
    bench/websocket/run.py --latency 10000,20000,40000   how long a text takes to the server and back
    bench/websocket/run.py --server plug      Elixir instead, with the same client and limits
    bench/websocket/run.py --client-cpu 1     the client on a core of its own

Both sides get a cgroup with a limit, and no swap. What the system needs for the connections counts
there too: that is about half of it. Every connection is a real one, with a server of the program
behind it that sends back what it gets, and all of them say something after every step.
"""
import argparse, csv, datetime, glob, os, signal, subprocess, sys, time

here = os.path.dirname(os.path.abspath(__file__))
a = argparse.ArgumentParser()
a.add_argument('--server', choices=['terium', 'plug', 'plug-small'], default='terium', help='`plug-small` has processes that give back memory after 0.5 s of silence, and not after 15 s')
a.add_argument('--most', type=int, default=1_000_000)
a.add_argument('--step', type=int, default=10_000)
a.add_argument('--memory', default='1G', help='for the server')
a.add_argument('--client-memory', default='1G')
a.add_argument('--server-cpu', default='0')
a.add_argument('--client-cpu', default='0')
a.add_argument('--latency', metavar='CONNECTIONS', help='measures this at each of these numbers, with a tenth of them sending every second, and then with 1,000')
a.add_argument('--save', action='store_true', help='writes bench/websocket/results.csv, or latency.csv, which report.html shows')
a = a.parse_args()


def elixir(silence):
    """One scheduler, which does not look for work before it sleeps, as in bench/http/run.py."""
    about = 'IO.puts(:code.lib_dir(:elixir)); IO.puts(:erlang.system_info(:otp_release)); IO.puts(:erlang.system_info(:emu_flavor))'
    lib, otp, flavor = subprocess.run(['elixir', '-e', about], capture_output=True, text=True, check=True).stdout.split()
    if flavor != 'jit': raise SystemExit('this Erlang was built without its JIT')
    folder = f'{here}/../http/plug'
    built = f'{folder}/_build/otp-{otp}'
    subprocess.run('mix deps.get --only prod && mix compile', shell=True, cwd=folder, env={**os.environ, 'MIX_ENV': 'prod', 'MIX_BUILD_PATH': os.path.abspath(built)}, check=True, stdout=subprocess.DEVNULL)
    sleepy = [w for kind in ('', 'dcpu', 'dio') for w in (f'+sbwt{kind}', 'none')]
    # Without `+Q` it has room for 65,536 connections.
    return ['env', f'WEBSOCKETS={silence}', 'erl', '-noshell', '+S', '1:1', '+Q', '262144', *sleepy, '-pa', *glob.glob(f'{built}/lib/*/ebin'), *glob.glob(f'{lib}/../*/ebin'),
            '-eval', '{ok, _} = application:ensure_all_started(plug_server)']


TERIUM = ['terium', 'run', '--threads=1']


def limited(name, memory, cpu, *command):
    unit = f'terium-bench-{name}-{os.getpid()}'
    p = subprocess.Popen(['systemd-run', '--user', '--scope', '-q', f'--unit={unit}', '-p', f'MemoryMax={memory}', '-p', 'MemorySwapMax=0', '-p', 'CPUQuota=100%',
                          'taskset', '-c', cpu, *command], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    for _ in range(100):
        group = subprocess.run(['systemctl', '--user', 'show', '-p', 'ControlGroup', '--value', f'{unit}.scope'], capture_output=True, text=True).stdout.strip()
        if group: return p, f'/sys/fs/cgroup{group}'
        time.sleep(0.05)
    raise SystemExit('systemd gives no cgroup')


def memory(group):
    """All of it, and the part that belongs to the program itself, in MB."""
    stat = dict(line.split() for line in open(f'{group}/memory.stat'))
    return int(open(f'{group}/memory.current').read()) / 1e6, int(stat['anon']) / 1e6


def cpu(group):
    return int(open(f'{group}/cpu.stat').readline().split()[1]) / 1e6


server, at = limited('server', a.memory, a.server_cpu, *(elixir(500 if a.server == 'plug-small' else 15_000) if a.server != 'terium' else [*TERIUM, f'{here}/server.terium']))
time.sleep(3)
empty = memory(at)


def save(name, rows):
    if not a.save or not rows: return
    rows = [{'date': datetime.date.today(), 'server': a.server, **r} for r in rows]
    file = f'{here}/{name}'
    others = [r for r in csv.DictReader(open(file)) if r['server'] != a.server] if os.path.exists(file) else []
    with open(file, 'w', newline='') as f:
        out = csv.DictWriter(f, rows[0], lineterminator='\n')
        out.writeheader()
        out.writerows(others + rows)


if a.latency:
    client, there = limited('client', a.client_memory, a.client_cpu, *TERIUM, f'{here}/latency.terium', *a.latency.split(','))
    rows = []
    print('connections  senders   sent   back  p50 ms  p90 ms  p99 ms  slowest  server CPU %  client CPU %  server MB')
    try:
        for line in client.stdout:
            words = line.split()
            if not os.path.exists(at):
                print('the server is gone')
                break
            if words == ['begin']:
                one, two = cpu(at), cpu(there)
            elif len(words) == 8 and words[0].isdigit():
                n = [int(w) for w in words]
                took = 8 # seconds of sending, and the rest is quiet
                r = dict(zip(['connections', 'senders', 'sent', 'back', 'p50', 'p90', 'p99', 'slowest'], n))
                r |= {'server_cpu': round((cpu(at) - one) / took * 100), 'client_cpu': round((cpu(there) - two) / took * 100), 'memory_mb': round(memory(at)[0])}
                rows.append(r)
                print('{connections:11,}{senders:9,}{sent:7}{back:7}{p50:8}{p90:8}{p99:8}{slowest:9}{server_cpu:14}{client_cpu:14}{memory_mb:11}'.format(**r), flush=True)
            else: print(line.rstrip())
    finally:
        for p in client, server:
            if p.poll() is None: p.send_signal(signal.SIGTERM)
    save('latency.csv', rows)
    sys.exit()

client, there = limited('client', a.client_memory, a.client_cpu, *TERIUM, f'{here}/client.terium', str(a.most), str(a.step))
rows, used = [], cpu(at)
print(f'empty: {empty[0]:.0f} MB, {empty[1]:.0f} MB of it the program')
print('connections  server MB  program MB  KB each  client MB  new per s  all echoed in ms  server CPU s')
try:
    for line in client.stdout:
        words = line.split()
        if len(words) != 3 or not words[0].isdigit():
            print('the end:', line.strip())
            continue
        count, new, echoed = map(int, words)
        if not os.path.exists(at): break
        (all_, own), (other, _), now = memory(at), memory(there), cpu(at)
        rows.append({'connections': count, 'memory_mb': round(all_, 1), 'program_mb': round(own, 1), 'new_per_s': round(a.step / new * 1000), 'echo_ms': echoed, 'cpu_s': round(now - used, 2)})
        print(f'{count:11,}{all_:11.0f}{own:12.0f}{(all_ - empty[0]) * 1000 / count:9.1f}{other:11.0f}{a.step / new * 1000:11.0f}{echoed:18,}{now - used:14.2f}', flush=True)
        used = now
    time.sleep(0.5)
    for name, p, group in ('server', server, at), ('client', client, there):
        if p.poll() not in (None, 0): print(f'the {name} is gone: {p.returncode}', p.stdout.read()[-500:].strip() if name == 'server' else '')
finally:
    for p in client, server:
        if p.poll() is None: p.send_signal(signal.SIGTERM)
save('results.csv', rows)
