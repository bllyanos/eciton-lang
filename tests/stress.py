#!/usr/bin/env python3
"""Runs programs with known output over and over, with any number of threads and on any cores, for
what goes wrong only now and then.

    tests/stress.py target/release/terium 60        so many seconds

With `--features scatter`, actors move between threads as often as they can, which finds more.
"""
import concurrent.futures as cf, contextlib, os, random, re, subprocess, sys, threading, time

# For the program with TLS.
os.environ['SSL_CERT_FILE'] = 'tests/tls/ca.pem'
os.chdir(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
terium, end = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else sys.exit(__doc__), time.time() + float(sys.argv[2])
cores = sorted(os.sched_getaffinity(0))
programs = [p for p in re.findall(r'"(programs/[^"]+)" \d+', open('tests/run.rs').read()) if not any(x in p for x in ('fib', 'crypto'))]
# Actors that crash, end and take each other along.
programs += ['programs/chaos.terium'] * (len(programs) // 2)
# Two that use the same file would find what the other one wrote.
alone = {p: threading.Lock() for p in programs if os.path.isfile(p) and '"/tmp/' in open(p).read()}


def once(seed):
    path = random.Random(seed).choice(programs)
    with alone.get(path, contextlib.nullcontext()): return run(seed)


def run(seed):
    r = random.Random(seed)
    path, threads = r.choice(programs), r.choice([1, 2, 3, 4, 8])
    on = r.sample(cores, min(len(cores), r.choice([1, 2, 4, 8])))
    how = f'{path} --threads={threads} on cores {on}'
    try: out = subprocess.run(['taskset', '-c', ','.join(map(str, on)), terium, 'run', f'--threads={threads}', path], capture_output=True, text=True, timeout=40)
    except subprocess.TimeoutExpired: return f'{how}: hangs'
    want = f"tests/expected/{path.split('/')[-1].removesuffix('.terium')}.txt"
    got = f'{out.stdout}--- errors\n{out.stderr}'
    is_right = got == open(want).read() if os.path.exists(want) else out.returncode == 0
    return None if is_right else f'{how}: ended with {out.returncode}\n{got[-800:]}'


seed, count, wrong = time.time_ns(), 0, []
with cf.ThreadPoolExecutor(6) as pool:
    waiting = set()
    while waiting or time.time() < end:
        while len(waiting) < 12 and time.time() < end:
            seed += 1
            waiting.add(pool.submit(once, seed))
        done, waiting = cf.wait(waiting, return_when=cf.FIRST_COMPLETED)
        count += len(done)
        wrong += [f.result() for f in done if f.result()]
print(f'{count} runs, {len(wrong)} wrong')
for w in wrong[:5]: print(w)
sys.exit(bool(wrong))
