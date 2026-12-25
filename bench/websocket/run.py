#!/usr/bin/env python3
"""How many WebSockets the server of swarm holds at once. Needs `swarm` and systemd.

    bench/websocket/run.py                    one core and 1 GB for the server, until it can hold no more
    bench/websocket/run.py --most 50000 --step 5000
    bench/websocket/run.py --client-cpu 1     the client on a core of its own

Both sides get a cgroup with a limit, and no swap. What the system needs for the connections counts
there too: that is about half of it. Every connection is a real one, with a server of the program
behind it that sends back what it gets, and all of them say something after every step.
"""
import argparse, csv, datetime, os, signal, subprocess, sys, time

here = os.path.dirname(os.path.abspath(__file__))
a = argparse.ArgumentParser()
a.add_argument('--most', type=int, default=1_000_000)
a.add_argument('--step', type=int, default=10_000)
a.add_argument('--memory', default='1G', help='for the server')
a.add_argument('--client-memory', default='1G')
a.add_argument('--server-cpu', default='0')
a.add_argument('--client-cpu', default='0')
a.add_argument('--save', action='store_true', help='writes bench/websocket/results.csv, which report.html shows')
a = a.parse_args()


def limited(name, memory, cpu, *command):
    unit = f'swarm-bench-{name}-{os.getpid()}'
    p = subprocess.Popen(['systemd-run', '--user', '--scope', '-q', f'--unit={unit}', '-p', f'MemoryMax={memory}', '-p', 'MemorySwapMax=0', '-p', 'CPUQuota=100%',
                          'taskset', '-c', cpu, 'swarm', 'run', '--threads=1', *command], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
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


server, at = limited('server', a.memory, a.server_cpu, f'{here}/server.swr')
time.sleep(1)
empty = memory(at)
client, there = limited('client', a.client_memory, a.client_cpu, f'{here}/client.swr', str(a.most), str(a.step))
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
if a.save and rows:
    with open(f'{here}/results.csv', 'w', newline='') as f:
        out = csv.DictWriter(f, ['date', *rows[0]], lineterminator='\n')
        out.writeheader()
        out.writerows({'date': datetime.date.today(), **r} for r in rows)
