#!/usr/bin/env python3
"""Throws broken input at everything that reads what others send: HTTP, JSON, YAML, regular expressions and more.

    tests/fuzz.py                      20 seconds for each
    tests/fuzz.py 600 yaml json        ten minutes for these two
    tests/fuzz.py --jobs 2 600         no more than two at the same time

It builds an `eciton` of its own in `target/fuzz`, which counts where it comes by. What it found before is in
`tests/fuzz/<what>`: those inputs once broke something, and it always begins with them. New inputs that come to
new places stay in `target/fuzz/inputs`, so the next run goes on from there. For a mistake, it says which file has
the input, and `target/fuzz/release/eciton fuzz <what> <file>` tries that alone.
"""
import argparse, concurrent.futures as cf, os, subprocess, sys, time

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FLAGS = ['-Cpasses=sancov-module', '-Cllvm-args=-sanitizer-coverage-level=3', '-Cllvm-args=-sanitizer-coverage-inline-8bit-counters', '-Cdebug-assertions', '-Coverflow-checks']


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('seconds', nargs='?', type=int, default=20)
    p.add_argument('what', nargs='*')
    p.add_argument('--build', action='store_true', help='and nothing else')
    p.add_argument('--jobs', type=int, default=os.cpu_count())
    a = p.parse_args()
    out = os.environ.get('CARGO_TARGET_DIR') or os.path.join(HOME, 'target', 'fuzz')
    subprocess.run(['cargo', 'rustc', '--locked', '--release', '--features', 'fuzz', '--bin', 'eciton', '--', *FLAGS], cwd=HOME, env={**os.environ, 'CARGO_TARGET_DIR': out}, check=True)
    if a.build: return
    eciton = os.path.join(out, 'release', 'eciton')
    what = a.what or subprocess.run([eciton, 'fuzz'], stdout=subprocess.PIPE, text=True).stdout.split()

    def one(name):
        known, folder = os.path.join(HOME, 'tests', 'fuzz', name), os.path.join(out, 'inputs', name)
        os.makedirs(folder, exist_ok=True)
        for file in sorted(os.listdir(known)) if os.path.isdir(known) else []:
            done = subprocess.run([eciton, 'fuzz', name, os.path.join(known, file)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace')
            if done.returncode: return False, f'{name}: again {os.path.join(known, file)}\n{done.stdout}'
        done = subprocess.run([eciton, 'fuzz', name, str(a.seconds), folder], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace')
        said, last = done.stdout, os.path.join(folder, 'last')
        if done.returncode and os.path.exists(last):
            data = open(last, 'rb').read()
            broke = os.path.join(folder, f'wrong-{int(time.time())}')
            open(broke, 'wb').write(data[8:8 + int.from_bytes(data[:8], 'little')])
            said += f'\n{name}: it ended with {done.returncode} at {broke}'
        return done.returncode == 0, said.strip()

    with cf.ThreadPoolExecutor(a.jobs) as pool:
        is_right = True
        for good, said in pool.map(one, what):
            print(said, flush=True)
            is_right &= good
    sys.exit(not is_right)


main()
