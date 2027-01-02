#!/usr/bin/env python3
"""Makes Eciton for other computers, out of the last commit and inside of Docker.

    ci/dist.py                             for x86_64-linux and aarch64-linux
    ci/dist.py aarch64-linux               only for that one
    ci/dist.py --test aarch64-linux        and runs the tests of whole programs with it, emulated if need be
    ci/dist.py --install aarch64-linux     and puts it where `eciton build --for aarch64-linux` finds it
    ci/dist.py --docker '--cpus 2 --memory 1g' ...   what else `docker run` should be told

The result is in `target/dist`. It is made on an old Linux on purpose: a program runs where the glibc
is not older than the one it was made with, and this way 2.27 of 2018 is enough. What was built with
`cargo` alone wants one that is about as new as that of its computer.

Nothing is installed here but two images of Docker, `eciton-dist` and `eciton-dist-test`.
"""
import argparse, gzip, hashlib, json, os, re, shlex, shutil, struct, subprocess, sys

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(HOME, 'target', 'dist')
# The compiler of C and the emulator of each system.
SYSTEMS = {'x86_64-linux': ('gcc', None), 'aarch64-linux': ('aarch64-linux-gnu-gcc', 'qemu-aarch64 -L /usr/aarch64-linux-gnu')}

BUILD = '''
FROM ubuntu:18.04
ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl gcc libc6-dev gcc-aarch64-linux-gnu libc6-dev-arm64-cross \\
 && curl -sSf https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --profile minimal --default-toolchain VERSION --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu --no-modify-path
'''
TEST = '''
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates git procps tzdata qemu-user libc6-arm64-cross libgcc-s1-arm64-cross
'''


def run(*command, **more): return subprocess.run(command, check=True, **more)


def said(*command, **more): return run(*command, stdout=subprocess.PIPE, text=True, **more).stdout.strip()


def image(name, text):
    print(f"making the image {name}", flush=True)
    run('docker', 'build', '--quiet', '--tag', name, '-', input=text, text=True, stdout=subprocess.DEVNULL)


def container(name, more, folders, env, *command):
    """Runs something as this user, so what it makes belongs to nobody else."""
    folders = [f'--volume={a}:{b}' for a, b in folders]
    env = [f'--env={k}={v}' for k, v in env.items()]
    # Folders of a home are closed to containers where SELinux runs, and this one is ours.
    return subprocess.run(['docker', 'run', '--rm', '--init', f'--name=eciton-dist-{os.getpid()}', '--security-opt=label=disable', f'--user={os.getuid()}:{os.getgid()}', *folders, *env, *more, name, *command])


def build(system, more):
    commit = said('git', '-C', HOME, 'rev-parse', '--short', 'HEAD')
    source = os.path.join(OUT, 'source')
    shutil.rmtree(source, ignore_errors=True)
    for folder in ['source', 'cargo', 'build']: os.makedirs(os.path.join(OUT, folder), exist_ok=True)
    git = subprocess.Popen(['git', '-C', HOME, 'archive', 'HEAD'], stdout=subprocess.PIPE)
    run('tar', '-xm', '-C', source, stdin=git.stdout)
    if git.wait(): sys.exit('git cannot give out the last commit')
    version = re.search(r'^version = "(.*)"', open(os.path.join(source, 'Cargo.toml')).read(), re.M)[1]
    target = system.replace('-linux', '-unknown-linux-gnu')
    name = target.replace('-', '_')
    env = {
        'CARGO_HOME': '/cargo', 'CARGO_TARGET_DIR': '/build', 'ECITON_COMMIT': commit, 'CARGO_PROFILE_RELEASE_DEBUG': '0', 'CARGO_PROFILE_RELEASE_STRIP': 'true',
        # The old linker does not know a mark of newer files for ARM, and says so for each of them.
        'RUSTFLAGS': '-A linker_messages',
        f'CC_{name}': SYSTEMS[system][0], f'CARGO_TARGET_{name.upper()}_LINKER': SYSTEMS[system][0],
    }
    if 'CARGO_BUILD_JOBS' in os.environ: env['CARGO_BUILD_JOBS'] = os.environ['CARGO_BUILD_JOBS']
    folders = [(source, '/source:ro'), (os.path.join(OUT, 'cargo'), '/cargo'), (os.path.join(OUT, 'build'), '/build')]
    cargo = lambda *what: container('eciton-dist', [*more, '--workdir=/source'], folders, env, 'cargo', 'build', '--locked', '--quiet', '--target', target, *what).returncode == 0
    runtimes = []
    is_right = cargo('--release', '--bin', 'eciton')
    for features in [], ['--features', 'small']:
        # What programs from `eciton build` begin with, see src/bundle.rs.
        is_right = is_right and cargo('--profile', 'slim', '--bin', 'eciton-rt', *features)
        if is_right: runtimes.append(gzip.compress(open(os.path.join(OUT, 'build', target, 'slim', 'eciton-rt'), 'rb').read(), 9, mtime=0))
    shutil.rmtree(source)
    if not is_right: sys.exit(f'{system} could not be built')
    out = os.path.join(OUT, f'eciton-{version}-{system}')
    shutil.copy2(os.path.join(OUT, 'build', target, 'release', 'eciton'), out)
    with open(out, 'ab') as f: f.write(b''.join(runtimes) + b''.join(struct.pack('<Q', len(r)) for r in runtimes) + b'eciton runtime 1')
    data = open(out, 'rb').read()
    open(out + '.sha256', 'w').write(f'{hashlib.sha256(data).hexdigest()}  {os.path.basename(out)}\n')
    glibc = max((tuple(map(int, v.split(b'.'))) for v in re.findall(rb'GLIBC_(\d+\.\d+)', data)))
    print(f'{os.path.relpath(out, HOME)}  {len(data) / 1e6:.1f} MB, Eciton {version} ({commit}), needs glibc {".".join(map(str, glibc))}', flush=True)
    return version, out


def test(system, file, more):
    """The tests are made and run for this computer, and the `eciton` that they start is the new one."""
    env = {**os.environ, 'CARGO_TARGET_DIR': os.path.join(HOME, 'target', 'ci')}
    lines = said('cargo', 'test', '--release', '--locked', '--no-run', '--test', 'run', '--message-format=json', cwd=HOME, env=env).splitlines()
    tests = [m['executable'] for m in map(json.loads, lines) if m.get('executable') and m['target']['name'] == 'run']
    start, emulator = file, SYSTEMS[system][1] if system != f'{os.uname().machine}-linux' else None
    if emulator:
        start = os.path.join(OUT, 'start')
        open(start, 'w').write(f'#!/bin/sh\nexec {emulator} {shlex.quote(file)} "$@"\n')
        os.chmod(start, 0o755)
    # Without the system's own support for foreign programs, no emulated one can start another that is not
    # `eciton` itself. And what the emulator holds counts as memory of the program.
    skipped = [w for name in ['builds', 'docs', 'packages_from_folders', 'asks_before_a_package_calls_c', 'gives_memory_back', 'sleeps_with_little'] for w in ('--skip', name)] if emulator else []
    folders = [(HOME, HOME + ':ro'), (start, os.path.join(HOME, 'target', 'ci', 'release', 'eciton') + ':ro')]
    return container('eciton-dist-test', [*more, f'--workdir={HOME}'], folders, {'HOME': '/tmp'}, tests[0], '--test-threads=2', *skipped).returncode == 0


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('system', nargs='*', help=' or '.join(SYSTEMS))
    p.add_argument('--test', action='store_true')
    p.add_argument('--install', action='store_true')
    p.add_argument('--docker', default='', metavar='options')
    a = p.parse_args()
    for s in a.system:
        if s not in SYSTEMS: sys.exit(f'there is no {s} here, only {" and ".join(SYSTEMS)}')
    if not shutil.which('docker'): sys.exit('this needs Docker, so nothing has to be installed on this computer')
    more, wrong = shlex.split(a.docker), []
    # The same compiler as here.
    image('eciton-dist', BUILD.replace('VERSION', said('rustc', '--version').split()[1]))
    if a.test: image('eciton-dist-test', TEST)
    for system in a.system or SYSTEMS:
        version, file = build(system, more)
        if a.test and not test(system, file, more):
            wrong.append(system)
            continue
        if a.install:
            shelf = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'eciton', version)
            os.makedirs(shelf, exist_ok=True)
            shutil.copy2(file, f'{shelf}/eciton-{system}.new')
            os.replace(f'{shelf}/eciton-{system}.new', f'{shelf}/eciton-{system}')
            print(f'{shelf}/eciton-{system}')
    if wrong: sys.exit(f'wrong: {", ".join(wrong)}')


main()
