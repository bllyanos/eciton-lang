#!/usr/bin/env python3
"""Lets a bank run for days, and looks whether it stays right. Needs Docker and nothing else.

    soak.py up                 the database, the bank, its branch on another node, and customers
    soak.py watch              notes every minute how large everything is, until it is ended
    soak.py faults [minutes]   breaks something every so many minutes (10), until it is ended
    soak.py report             what came out so far
    soak.py down               takes all of it away. The notes stay

    soak.py alone 24 24        all of that by itself, in a container that nobody has to look after:
                               24 hours of steady work, then 24 with faults, then notes/report.txt.
                               It goes on where it was if the computer starts again

Everything that this makes is called eciton-soak-..., and it touches nothing else. No port is open,
the network leads nowhere, and the disk that gets full is one of 64 MB in memory. Notes go to the
folder `notes` beside this file.
"""
import contextlib, datetime, io, json, os, re, statistics, subprocess, sys, threading, time

HOME = os.path.dirname(os.path.abspath(__file__))
NOTES = os.path.join(HOME, 'notes')
IMAGE = os.environ.get('SOAK_IMAGE', 'eciton-soak:latest')
CUSTOMERS = os.environ.get('CUSTOMERS', '100')
PLACE = os.environ.get('CPUSET')  # the cores that all of it may use
A = 'eciton-soak-'
NET, DB, BANK, WHO, DATA, HOLD = A + 'net', A + 'db', A + 'bank', A + 'customers', A + 'data', A + 'holder'
RUNNER, BRANCH = A + 'runner', A + 'branch'
OURS = [RUNNER, WHO, BANK, BRANCH, HOLD, DB]


def docker(*args, check=True):
    done = subprocess.run(['docker', *args], capture_output=True, text=True)
    if check and done.returncode: sys.exit(f'docker {" ".join(args)}: {done.stderr.strip()}')
    return done.stdout.strip()


def now(): return datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')


def note(file, **values):
    os.makedirs(NOTES, exist_ok=True)
    with open(os.path.join(NOTES, file), 'a') as f: f.write(json.dumps({'at': now(), **values}) + '\n')


def notes(file):
    path = os.path.join(NOTES, file)
    return [json.loads(l) for l in open(path)] if os.path.exists(path) else []


def start(name, cpus, memory, *args):
    docker('run', '-d', '--name', name, '--network', NET, '--cpus', cpus, '--memory', memory, '--log-opt', 'max-size=20m', '--log-opt', 'max-file=5',
           *(['--cpuset-cpus', PLACE] if PLACE else []), *args)


def up():
    tls = os.path.join(HOME, 'tls')
    if not os.path.exists(tls):
        os.makedirs(tls)
        subprocess.run(['openssl', 'req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-days', '365', '-subj', '/CN=bank', '-addext', 'subjectAltName=DNS:bank',
                        '-addext', 'basicConstraints=critical,CA:FALSE', '-keyout', f'{tls}/server.key', '-out', f'{tls}/server.pem'], check=True, capture_output=True)
    docker('network', 'create', '--internal', NET)
    docker('volume', 'create', '--opt', 'type=tmpfs', '--opt', 'device=tmpfs', '--opt', 'o=size=64m', DATA)
    # It keeps that disk there while the bank is gone.
    start(HOLD, '0.1', '96m', '-v', f'{DATA}:/data', '--entrypoint', 'sleep', '--init', IMAGE, 'infinity')
    start(DB, '0.8', '768m', '--network-alias', 'db', '--restart', 'unless-stopped', '-e', 'POSTGRES_PASSWORD=secret', '-v', f'{A}db:/var/lib/postgresql/data', '--shm-size', '128m', 'postgres:17-alpine')
    # One of its own beside the default, as `disconnect` takes the alias along.
    start(BANK, '1', '512m', '--network-alias', 'bank', '--restart', 'unless-stopped', '--init', '-v', f'{DATA}:/data', '-v', f'{tls}:/tls:ro,z',
          '-e', 'DATABASE=postgres://postgres:secret@db/postgres?pool=20', '-e', 'LOG_FORMAT=json', IMAGE, 'bank')
    start(BRANCH, '0.4', '256m', '--network-alias', 'branch', '--restart', 'unless-stopped', '--init', '-e', 'LOG_FORMAT=json', IMAGE, 'branch')
    start(WHO, '0.6', '512m', '--restart', 'unless-stopped', '--init', '-v', f'{tls}:/tls:ro,z', '-e', 'SSL_CERT_FILE=/tls/server.pem', '-e', 'BANK=https://bank:8443', '-e', f'CUSTOMERS={CUSTOMERS}', IMAGE, 'customers')
    note('faults.jsonl', what='up', image=docker('image', 'inspect', '--format', '{{.Id}}', IMAGE))
    print('it runs')


def minutes():
    """What the customers said, once a minute."""
    for line in docker('logs', WHO).splitlines():
        if line.startswith('{"at"'): yield json.loads(line)


def look():
    # The bank is the child of `init`.
    inside = docker('exec', BANK, 'sh', '-c', 'p=$(pidof soak | tr " " "\\n" | sort -n | tail -1); grep -E "VmRSS|VmHWM|Threads|RssAnon" /proc/$p/status; ls /proc/$p/fd | wc -l; cat /proc/$p/stat; du -sk /data | cut -f1', check=False)
    values = dict(re.findall(r'(\w+):\s+(\d+)', inside))
    lines = inside.splitlines()
    out = {k: int(v) for k, v in values.items()}
    if len(lines) >= 7: out |= {'fds': int(lines[4]), 'cpu': sum(map(int, lines[5].rpartition(')')[2].split()[11:13])) / 100, 'data_kb': int(lines[6])}
    # The customers live as long as the bank, and open connections instead of taking them.
    theirs = docker('exec', WHO, 'sh', '-c', 'grep RssAnon /proc/$(pidof soak | tr " " "\\n" | sort -n | tail -1)/status', check=False)
    if found := re.search(r'(\d+) kB', theirs): out['customers_anon'] = int(found[1])
    theirs = docker('exec', BRANCH, 'sh', '-c', 'p=$(pidof soak | tr " " "\\n" | sort -n | tail -1); grep RssAnon /proc/$p/status; ls /proc/$p/fd | wc -l', check=False)
    if found := re.search(r'(\d+) kB\s+(\d+)', theirs): out |= {'branch_anon': int(found[1]), 'branch_fds': int(found[2])}
    for name in [DB, WHO]:
        out[name.removeprefix(A)] = docker('stats', '--no-stream', '--format', '{{.MemUsage}}', name, check=False).split('/')[0].strip()
    out['db_size'] = docker('exec', DB, 'psql', '-U', 'postgres', '-Atc', 'select pg_database_size(current_database())', check=False)
    out['restarts'] = {n.removeprefix(A): docker('inspect', '--format', '{{.RestartCount}}', n, check=False) for n in [BANK, BRANCH, WHO, DB]}
    return out


def watch():
    # Logs are cut at some point, so what the customers say is kept here as well.
    known = {m['at'] for m in notes('minutes.jsonl')}
    os.makedirs(NOTES, exist_ok=True)
    while True:
        begun = time.time()
        note('sizes.jsonl', **look())
        for m in minutes():
            if m['at'] in known: continue
            known.add(m['at'])
            with open(os.path.join(NOTES, 'minutes.jsonl'), 'a') as f: f.write(json.dumps(m) + '\n')
        time.sleep(max(1, 60 - (time.time() - begun)))


def crash_bank(): docker('kill', '-s', 'KILL', BANK); time.sleep(3); docker('start', BANK)
def end_bank(): docker('stop', BANK); docker('start', BANK)
def freeze_bank(): docker('pause', BANK); time.sleep(20); docker('unpause', BANK)
def crash_db(): docker('kill', '-s', 'KILL', DB); time.sleep(10); docker('start', DB)
def end_db(): docker('restart', DB)
def freeze_db(): docker('pause', DB); time.sleep(20); docker('unpause', DB)
def cut_db(): docker('network', 'disconnect', NET, DB); time.sleep(20); docker('network', 'connect', '--alias', 'db', NET, DB)
def cut_bank(): docker('network', 'disconnect', NET, BANK); time.sleep(20); docker('network', 'connect', '--alias', 'bank', NET, BANK)
def fill_disk(): docker('exec', HOLD, 'sh', '-c', 'dd if=/dev/zero of=/data/full bs=1M 2>/dev/null; true'); time.sleep(30); docker('exec', HOLD, 'rm', '-f', '/data/full')
def start_on_full_disk():
    docker('kill', '-s', 'KILL', BANK)
    docker('exec', HOLD, 'sh', '-c', 'dd if=/dev/zero of=/data/full bs=1M 2>/dev/null; true')
    docker('start', BANK)
    time.sleep(30)
    docker('exec', HOLD, 'rm', '-f', '/data/full')
def crash_both(): docker('kill', '-s', 'KILL', BANK, DB); time.sleep(3); docker('start', BANK, DB)


def crash_branch(): docker('kill', '-s', 'KILL', BRANCH); time.sleep(3); docker('start', BRANCH)
def end_branch(): docker('stop', BRANCH); docker('start', BRANCH)
def freeze_branch(): docker('pause', BRANCH); time.sleep(20); docker('unpause', BRANCH)
def cut_branch(): docker('network', 'disconnect', NET, BRANCH); time.sleep(20); docker('network', 'connect', '--alias', 'branch', NET, BRANCH)
def strangers():
    """Connections to the port of the cluster that say nothing, while the branch starts again."""
    docker('kill', '-s', 'KILL', BRANCH)
    docker('exec', '-d', HOLD, 'bash', '-c', 'for round in 1 2 3 4 5 6; do for i in $(seq 40); do exec {f}<>/dev/tcp/bank/7000; done; sleep 5; done 2>/dev/null')
    time.sleep(3)
    docker('start', BRANCH)


FAULTS = [fill_disk, start_on_full_disk, crash_branch, crash_both, crash_bank, freeze_branch, end_bank, freeze_bank, cut_branch, crash_db, end_db, end_branch, freeze_db, cut_db, strangers, cut_bank]


def says(path, wanted):
    """Whether the bank answers with this. Asked from inside, as nobody else can reach it."""
    return bool(docker('exec', HOLD, 'bash', '-c', f'exec 3<>/dev/tcp/bank/8080 && printf "GET {path} HTTP/1.1\\r\\nhost: bank\\r\\nconnection: close\\r\\n\\r\\n" >&3 && timeout 3 grep -m1 -o "{wanted}" <&3', check=False))


def works(): return says('/books', '\\"total\\"')
def reaches_branch(): return says('/sum/1/20000/22000', '42001')


def faults(every, until=float('inf')):
    k = len([n for n in notes('faults.jsonl') if n['what'] != 'up'])
    while time.time() < until:
        fault = FAULTS[k % len(FAULTS)]
        k += 1
        begun = time.time()
        try: fault()
        finally: docker('unpause', BANK, BRANCH, DB, check=False)
        over = time.time()
        while not works() and time.time() - over < 600: time.sleep(0.5)
        works_after = round(time.time() - over, 1)
        while not reaches_branch() and time.time() - over < 600: time.sleep(0.5)
        note('faults.jsonl', what=fault.__name__, lasted=round(over - begun, 1), works_after=works_after, branch_after=round(time.time() - over, 1))
        time.sleep(max(1, every * 60 - (time.time() - begun)))


def report():
    broken = [f['at'] for f in notes('faults.jsonl') if f['what'] != 'up']
    if broken:
        # From before the first one began.
        first = min(broken)
        first = (datetime.datetime.fromisoformat(first) - datetime.timedelta(minutes=2)).strftime('%Y-%m-%dT%H:%M:%SZ')
        print('=== while nothing was broken\n')
        part('', first)
        print('\n=== with faults\n')
        part(first, '9')
    else: part('', '9')


def part(after, before):
    ms = sorted({m['at']: m for m in [*notes('minutes.jsonl'), *minutes()]}.values(), key=lambda m: m['at'])
    ms = [m for m in ms if after <= m['at'] < before]
    if not ms: return print('nobody said anything yet')
    last = ms[-1]
    total = lambda k: sum(m[k] for m in ms)
    print(f'{ms[0]["at"]} to {last["at"]}, {len(ms)} minutes\n')
    print(f'requests            {total("done"):>12,}  ({total("done") / len(ms) / 60:.0f}/s), and {total("failed"):,} failed')
    print(f'half within         {statistics.median(m["p50"] for m in ms):>12} ms, 99 of 100 within {statistics.median(m["p99"] for m in ms)} ms, slowest {max(m["slowest"] for m in ms)} ms')
    print(f'longest silence     {max(m["longest_gap"] for m in ms) / 1000:>12.1f} s')
    # These count from the start of the customers, who begin anew if the computer does.
    def whole(k):
        ends = [m[k] for m, n in zip(ms, ms[1:]) if n['promised'] < m['promised']] + [last[k]]
        return sum(ends)
    print(f'deals promised      {whole("promised"):>12,}, found again {whole("kept"):,}, still to look at {last["unchecked"]:,}')
    # Some are always just being looked at. Those that are missing in every one of the last minutes were forgotten by the customers.
    forgotten = min(m['promised'] - m['kept'] - m['lost'] - m['unchecked'] for m in ms[-60:])
    for k, n in [*((k, whole(k)) for k in ['lost', 'wrong_total', 'wrong_answers', 'failed_jobs']), ('never looked at', forgotten)]:
        print(f'{k:<20}{n:>12}{"" if not n else "   <-- this has to be 0"}')
    for p in dict.fromkeys(p for m in ms for p in m['problems']): print('   ', p)
    reasons = {}
    for m in ms:
        for r, n in m['reasons'].items(): reasons[r] = reasons.get(r, 0) + n
    for r, n in sorted(reasons.items(), key=lambda x: -x[1])[:12]: print(f'    {n:>8}  {r}')
    sizes = [s for s in notes('sizes.jsonl') if 'RssAnon' in s and after <= s['at'] < before]
    if sizes:
        print('\n                       memory (MB)  of customers  of the branch  files open  threads   database (MB)')
        step = max(1, len(sizes) // 12)
        for s in sizes[::step] + ([sizes[-1]] if (len(sizes) - 1) % step else []):
            print(f'{s["at"]}   {s["RssAnon"] / 1024:>11.1f}  {s.get("customers_anon", 0) / 1024:>12.1f}  {s.get("branch_anon", 0) / 1024:>13.1f}  {s.get("fds", 0):>10}  {s["Threads"]:>7}   {int(s["db_size"] or 0) / 1e6:>13.1f}')
        print(f'restarts by themselves: {sizes[-1]["restarts"]}')
    broken = {}
    for f in notes('faults.jsonl'):
        if f['what'] != 'up' and after <= f['at'] < before: broken.setdefault(f['what'], []).append((f['works_after'], f.get('branch_after', 0)))
    if broken: print('\nbroken, and works again after (seconds), and reaches the branch after')
    for name, times in broken.items():
        own, other = zip(*times)
        print(f'    {name:<18} {len(times):>4} times, mostly {statistics.median(own)}, at most {max(own)}; the branch mostly {statistics.median(other)}, at most {max(other)}')


def alone(steady, broken):
    text = 'FROM docker:cli\nRUN apk add --no-cache python3 openssl\n'
    subprocess.run(['docker', 'build', '--quiet', '--tag', RUNNER, '-'], input=text, text=True, check=True, stdout=subprocess.DEVNULL)
    socket = '/var/run/docker.sock'
    docker('run', '-d', '--name', RUNNER, '--restart', 'unless-stopped', '--init', '--network', 'none', '--cpus', '0.2', '--memory', '256m', '--security-opt', 'label=disable',
           '--user', f'{os.getuid()}:{os.stat(socket).st_gid}', '-v', f'{socket}:{socket}', '-v', f'{HOME}:{HOME}', '-e', f'SOAK_IMAGE={IMAGE}', '-e', f'CUSTOMERS={CUSTOMERS}', '-e', f'EVERY={os.environ.get("EVERY", 10)}', *(['-e', f'CPUSET={PLACE}'] if PLACE else []),
           '--entrypoint', 'python3', RUNNER, '-u', os.path.join(HOME, 'soak.py'), 'plan', str(steady), str(broken))
    print(f'it runs by itself: {steady} hours, then {broken} with faults. notes/report.txt is made anew every ten minutes')


def plan(steady, broken):
    if not notes('plan.jsonl'):
        up()
        note('plan.jsonl', begun=time.time())
    begun = notes('plan.jsonl')[0]['begun']
    change, end = begun + steady * 3600, begun + (steady + broken) * 3600
    threading.Thread(target=lambda: again(watch), daemon=True).start()
    threading.Thread(target=lambda: again(write_report), daemon=True).start()
    # In the middle of a fault the computer may have gone off.
    docker('unpause', BANK, BRANCH, DB, check=False)
    for name, alias in [(DB, 'db'), (BANK, 'bank'), (BRANCH, 'branch')]: docker('network', 'connect', '--alias', alias, NET, name, check=False)
    if time.time() < end: docker('start', *OURS[1:], check=False)
    time.sleep(max(0, change - time.time()))
    while time.time() < end:
        try: faults(float(os.environ.get('EVERY', 10)), end)
        except SystemExit as e: note('trouble.jsonl', what=str(e)); time.sleep(60)
    # Whatever is late has half an hour before it counts as lost.
    if not any(n.get('over') for n in notes('plan.jsonl')):
        time.sleep(35 * 60 if broken >= 1 else 60)
        docker('exec', HOLD, 'rm', '-f', '/data/full', check=False)
        time.sleep(90)
        docker('stop', WHO, check=False)
        note('plan.jsonl', over=True)
    while True: time.sleep(3600)


def again(work):
    while True:
        try: work()
        except (Exception, SystemExit) as e: note('trouble.jsonl', what=f'{type(e).__name__}: {e}')
        time.sleep(60)


def write_report():
    out = io.StringIO()
    with contextlib.redirect_stdout(out): report()
    phase = 'It is over.' if any(n.get('over') for n in notes('plan.jsonl')) else 'It still runs.'
    with open(os.path.join(NOTES, 'report.txt.new'), 'w') as f: f.write(f'{phase} {now()}\n\n{out.getvalue()}')
    os.replace(os.path.join(NOTES, 'report.txt.new'), os.path.join(NOTES, 'report.txt'))
    time.sleep(540)


def down():
    for name in OURS: docker('rm', '-f', name, check=False)
    for name in [DATA, A + 'db']: docker('volume', 'rm', name, check=False)
    docker('network', 'rm', NET, check=False)
    print('it is gone, and the notes are still in', NOTES)


command, *rest = sys.argv[1:] or ['help']
if command == 'faults': faults(float(rest[0]) if rest else 10)
elif command in ['alone', 'plan'] and len(rest) == 2: globals()[command](*map(float, rest))
elif command in ['up', 'watch', 'report', 'down'] and not rest: globals()[command]()
else: sys.exit(__doc__)
