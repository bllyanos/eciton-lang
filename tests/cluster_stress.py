#!/usr/bin/env python3
"""Nodes under load that are killed, asked to stop, frozen and torn apart, and afterwards have to agree
about every name.

    tests/cluster_stress.py target/release/terium 60 [seed]      so many seconds of trouble
"""
import os, random, signal, socket, subprocess, sys, tempfile, threading, time

os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
terium, seconds = os.path.abspath(sys.argv[1]), float(sys.argv[2])
seed = int(sys.argv[3]) if len(sys.argv) > 3 else random.randrange(1 << 30)
r, N = random.Random(seed), 5
folder = tempfile.mkdtemp(prefix='terium-crowd-')
code = os.path.join(folder, 'crowd.terium')
with open(code, 'w') as f: f.write(open('tests/cluster/crowd.terium').read())
print('seed', seed, flush=True)


def free_port(tried=set()):
    """Below those that the system gives to connections, or one could have it while its node is away."""
    while True:
        port = 10000 + (os.getpid() * 37 + len(tried)) % 20000
        tried.add(port)
        with socket.socket() as s:
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            try: s.bind(('127.0.0.1', port))
            except OSError: continue
        return port


class Way:
    """How one node gets to another, until somebody cuts it."""
    def __init__(self, target):
        self.target, self.is_cut, self.open = target, False, []
        self.door = socket.create_server(('127.0.0.1', 0))
        self.port = self.door.getsockname()[1]
        threading.Thread(target=self.serve, daemon=True).start()

    def serve(self):
        while True:
            a, _ = self.door.accept()
            try:
                if self.is_cut: raise OSError
                b = socket.create_connection(('127.0.0.1', self.target), 2)
                b.settimeout(None)
            except OSError:
                a.close()
                continue
            self.open = [s for s in self.open if s.fileno() >= 0] + [a, b]
            for x, y in ((a, b), (b, a)): threading.Thread(target=self.pass_on, args=(x, y), daemon=True).start()

    def pass_on(self, a, b):
        try:
            while data := a.recv(1 << 16): b.sendall(data)
        except OSError: pass
        for s in (a, b):
            try: s.shutdown(socket.SHUT_RDWR)
            except OSError: pass

    def cut(self):
        self.is_cut = True
        for s in self.open:
            try: s.shutdown(socket.SHUT_RDWR)
            except OSError: pass


class Node:
    def __init__(self, i): self.i, self.port, self.runs, self.child = i, free_port(), 0, None

    def start(self):
        self.runs += 1
        self.said, self.ready = [], threading.Event()
        find = ','.join(f'127.0.0.1:{ways[self.i, j].port}' for j in range(N) if j != self.i)
        env = {**os.environ, 'NODE': f'n{self.i}.{self.runs}', 'PORT': str(self.port), 'FIND': find}
        self.child = subprocess.Popen([terium, 'run', f'--threads={r.choice([1, 2, 4])}', code], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(os.path.join(folder, f'{self.i}.log'), 'a'), text=True)
        threading.Thread(target=self.listen, args=(self.child, self.said), daemon=True).start()

    def listen(self, child, said):
        for line in child.stdout: said.append(line.strip())

    def ask(self, what, patience=30):
        before = len(self.said)
        self.child.stdin.write(what + '\n')
        self.child.stdin.flush()
        until = time.time() + patience
        while time.time() < until:
            found = [l for l in self.said[before:] if l.startswith('= ')]
            if found: return found[0][2:]
            if self.child.poll() is not None: break
            time.sleep(0.01)
        problem(f'n{self.i}.{self.runs} does not answer `{what}`, code {self.child.poll()}')

    def stop(self, how):
        self.child.send_signal(how)
        try: code = self.child.wait(15)
        except subprocess.TimeoutExpired: problem(f'n{self.i}.{self.runs} does not end after {how}, pid {self.child.pid}')
        if code != -how: problem(f'n{self.i}.{self.runs} ended with {code}')


def problem(what):
    print('WRONG:', what, '\nseed', seed, 'logs in', folder, flush=True)
    if '--keep' not in sys.argv: [n.child.kill() for n in nodes if n.child and n.child.poll() is None]
    os._exit(1)


nodes = [Node(i) for i in range(N)]
ways = {(i, j): Way(nodes[j].port) for i in range(N) for j in range(N) if i != j}
for n in nodes: n.start()
count, frozen = {}, []
end = time.time() + seconds
while time.time() < end:
    time.sleep(r.uniform(0.2, 1.5))
    what = r.choice(['kill', 'term', 'freeze', 'split', 'split', 'mend', 'mend', 'cut one', 'away'])
    count[what] = count.get(what, 0) + 1
    n = r.choice(nodes)
    if n.child.poll() is not None: problem(f'n{n.i}.{n.runs} ended on its own with {n.child.poll()}')
    if what == 'kill': n.stop(signal.SIGKILL); n.start()
    elif what == 'term' and any('= ready' in l for l in n.said): n.stop(signal.SIGTERM); n.start()
    elif what == 'freeze':
        n.child.send_signal(signal.SIGSTOP)
        time.sleep(r.uniform(0.1, 2))
        n.child.send_signal(signal.SIGCONT)
    elif what == 'split':
        side = {i: r.random() < 0.5 for i in range(N)}
        for (i, j), w in ways.items():
            if side[i] != side[j]: w.cut()
    elif what == 'cut one':
        # Only these two do not see each other any more, while all others do.
        i, j = r.sample(range(N), 2)
        ways[i, j].cut(); ways[j, i].cut()
    elif what == 'away':
        n.stop(signal.SIGKILL)
        time.sleep(r.uniform(0.5, 2))
        n.start()
    elif what == 'mend':
        for w in ways.values(): w.is_cut = False
for w in ways.values(): w.is_cut = False
until = time.time() + 40
while not all(any('= ready' in l for l in n.said) for n in nodes) or not all(n.ask('nodes') == str(N) for n in nodes):
    if time.time() > until: problem(f'they do not find each other: {[n.ask("nodes") for n in nodes]}')
    time.sleep(0.3)
done = [int(n.ask('rest', 90)) for n in nodes]
time.sleep(2)
found = [n.ask('holders').split() for n in nodes]
if any(f != found[0] for f in found) or 'dead' in found[0]: problem('they do not agree:\n' + '\n'.join(' '.join(f) for f in found))
memory = [int(next(l for l in open(f'/proc/{n.child.pid}/status') if l.startswith('VmRSS')).split()[1]) // 1024 for n in nodes]
for n in nodes: n.child.stdin.close()
codes = [n.child.wait(10) for n in nodes]
if any(codes): problem(f'they ended with {codes}')
said = ''.join(open(os.path.join(folder, f)).read() for f in os.listdir(folder) if f.endswith('.log'))
if 'panicked' in said or 'makes no sense' in said or 'deadlock' in said: problem('somebody complained in the logs')
print('trouble', count, '\ndone', done, 'since each started last\nnames held by', {x: found[0].count(x) for x in sorted(set(found[0]))}, '\nMB', memory, '\nsame name twice', said.count('two nodes had the same name'), 'times\nall right')
