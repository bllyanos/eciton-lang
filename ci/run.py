#!/usr/bin/env python3
"""Everything that has to be right before something is released. Nobody starts it but you.

    ci/run.py              what is in this folder now
    ci/run.py --commit     the last commit, in a copy without anything else
    ci/run.py --quick      without the minute of stress
    ci/run.py --stress 600 with ten minutes of it

It builds in `target/ci`, so the `eciton` that you use stays as it is.
"""
import argparse, concurrent.futures as cf, os, shutil, signal, subprocess, sys, time

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(HOME, 'target', 'ci')
PASSED = os.path.join(OUT, 'passed') # a line for each commit with nothing wrong


def copy_of(commit):
    """The files of a commit, new enough for cargo to look at all of them again."""
    folder = os.path.join(OUT, 'copy')
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(folder)
    git = subprocess.Popen(['git', '-C', HOME, 'archive', commit], stdout=subprocess.PIPE)
    subprocess.run(['tar', '-xm', '-C', folder], stdin=git.stdout, check=True)
    if git.wait(): sys.exit(f'there is no commit {commit}')
    return folder


def mark_of(commit):
    """What was looked at: the files of a commit, whatever it is called, and the compiler."""
    said = lambda *command: subprocess.run(command, cwd=HOME, check=True, capture_output=True, text=True).stdout.strip()
    return f"{said('git', 'rev-parse', commit + '^{tree}')} {said('rustc', '--version')}"


def is_done(commit):
    """Whether all of this was right already for exactly these files."""
    try: return mark_of(commit) in open(PASSED).read().splitlines()
    except FileNotFoundError: return False


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--commit', nargs='?', const='HEAD', metavar='which')
    p.add_argument('--quick', action='store_true')
    p.add_argument('--stress', type=int, default=60, metavar='seconds')
    a = p.parse_args()
    # A shell that starts this with `&` lets it ignore Ctrl-C, and so would every program that a test wants to stop like that.
    signal.signal(signal.SIGINT, signal.default_int_handler)
    # Now, as somebody may commit while this runs.
    mark = mark_of(a.commit) if a.commit and not a.quick and a.stress >= 60 else None
    folder = copy_of(a.commit) if a.commit else HOME
    start, wrong = time.time(), []

    def step(name, *command, **env):
        """Runs one thing, and says at once how it went."""
        began = time.time()
        # In a group of its own, so whatever hangs goes along with what it has started.
        job = subprocess.Popen(command, cwd=folder, env={**os.environ, 'CARGO_TARGET_DIR': OUT, **env}, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors='replace', start_new_session=True)
        # A build from nothing takes minutes, and everything else seconds.
        patience = 1800 if name.startswith('build') else a.stress + 180
        try: said, _ = job.communicate(timeout=patience)
        except subprocess.TimeoutExpired:
            os.killpg(job.pid, signal.SIGKILL)
            said = job.communicate()[0] + f'\nnot done after {patience} s, so it hangs'
        except BaseException:
            os.killpg(job.pid, signal.SIGKILL)
            raise
        is_right = job.returncode == 0
        print(f'{"ok   " if is_right else "WRONG"} {name:<34} {time.time() - began:6.1f} s', flush=True)
        if not is_right:
            wrong.append(name)
            print('\n'.join('      ' + l for l in said.splitlines()[-60:]), flush=True)
        return is_right

    # If the memory runs out, this goes first, and not what somebody is working with.
    if os.path.exists('/proc/self/oom_score_adj'):
        with open('/proc/self/oom_score_adj', 'w') as f: f.write('1000')

    def together(*steps):
        with cf.ThreadPoolExecutor(len(steps)) as pool: return all([f.result() for f in [pool.submit(step, *s[0], **s[1]) for s in steps]])

    of = lambda *command, **env: (command, env)
    strict = {'RUSTFLAGS': '-D warnings'}
    builds = [of('build, and the tests', 'cargo', 'test', '--locked', '--release', '--no-run', **strict)]
    if not a.quick: builds.append(of('build for stress', 'cargo', 'build', '--locked', '--release', '--features', 'scatter', CARGO_TARGET_DIR=os.path.join(OUT, 'scatter'), **strict))
    if not a.quick: builds.append(of('build for broken input', sys.executable, 'tests/fuzz.py', '--build', CARGO_TARGET_DIR=os.path.join(OUT, 'fuzz')))
    if together(*builds):
        eciton = os.path.join(OUT, 'release', 'eciton')
        examples = sorted(e for e in os.listdir(os.path.join(folder, 'examples')) if os.path.exists(os.path.join(folder, 'examples', e, 'eciton.toml')))
        together(
            of('tests of the compiler', 'cargo', 'test', '--locked', '--release', '--bin', 'eciton', **strict),
            of('tests of the language server', 'cargo', 'test', '--locked', '--release', '--test', 'lsp', **strict),
            of('tests of whole programs', 'cargo', 'test', '--locked', '--release', '--test', 'run', **strict),
            of('tests of several nodes', 'cargo', 'test', '--locked', '--release', '--test', 'cluster', **strict),
            of('documentation', eciton, 'docs', '--check', '.'),
            *[of(f'memory that stays, {i} of 4', sys.executable, 'tests/leaks/run.py', eciton, f'{i}/4') for i in range(1, 5)],
            of('memory that stays, with TLS', sys.executable, 'tests/leaks/run.py', eciton, 'ws_bye,ws_cut,stream_cut,events_cut,big_cut,body_cut,bad_request,hello', TLS='1'),
            of('what others would do to it', sys.executable, 'tests/hostile/run.py', eciton),
            of('style', eciton, 'format', '--check', 'src', 'examples', 'programs'),
            of('licenses', sys.executable, 'ci/licenses.py', '--check'),
            *[of(f'example {e}', eciton, 'test', f'examples/{e}') for e in examples],
        )
        if not a.quick: step('broken input', sys.executable, 'tests/fuzz.py', '--jobs', '4', '12', CARGO_TARGET_DIR=os.path.join(OUT, 'fuzz'))
        # Alone, as it is about time.
        if not a.quick: step('stress', sys.executable, 'tests/stress.py', os.path.join(OUT, 'scatter', 'release', 'eciton'), str(a.stress))
        if not a.quick: step('stress of a cluster', sys.executable, 'tests/cluster_stress.py', os.path.join(OUT, 'scatter', 'release', 'eciton'), str(a.stress / 2))
    print(f'\n{"all right" if not wrong else "wrong: " + ", ".join(wrong)}, after {time.time() - start:.0f} s')
    if mark and not wrong:
        with open(PASSED, 'a') as f: f.write(mark + '\n')
    sys.exit(bool(wrong))


if __name__ == '__main__': main()
