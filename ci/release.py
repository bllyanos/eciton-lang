#!/usr/bin/env python3
"""Makes a version: number, changelog, commit, tag, and a file to give away.

    ci/release.py 0.2.0             looks at everything first, unless ci/run.py --commit has done so for the same files, in any worktree
    ci/release.py 0.2.0 --try       says what it would do

What is new has to stand in CHANGELOG.md under `## Unreleased`. Nothing leaves this computer: at
the end it says how to push. The result is in `target/dist`, and also where projects with
`eciton = "0.2"` find it, beside older versions: ~/.local/share/eciton/0.2.0/eciton
"""
import datetime, hashlib, os, platform, re, shutil, subprocess, sys
sys.dont_write_bytecode = True # a folder more, and ci/publish.py says that something is not committed
import run, runtimes

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(HOME)
FILES = ['Cargo.toml', 'Cargo.lock', 'CHANGELOG.md']
# These say which version they are for, and an example does not even start with another one.
NAMED = ['docs/guide/production.md', 'docs/guide/start.md', 'docs/home.md', 'examples/chat_cluster/Dockerfile', 'examples/chat_cluster/compose.yaml', 'examples/deploy/eciton.toml', 'install.sh', 'site/Dockerfile']
FILES += NAMED


def git(*args): return subprocess.run(['git', *args], check=True, capture_output=True, text=True).stdout.strip()


def change(file, pattern, by, most=1):
    text = open(file).read()
    new, n = re.subn(pattern, by, text, count=most, flags=re.M)
    if not n: sys.exit(f'{file} does not look as it should')
    if not is_try: open(file, 'w').write(new)


args = [a for a in sys.argv[1:] if a != '--try']
is_try = '--try' in sys.argv
if len(args) != 1 or not re.fullmatch(r'\d+\.\d+\.\d+', args[0]): sys.exit(__doc__)
version, tag = args[0], 'v' + args[0]
number = lambda v: tuple(map(int, v.split('.')))

if git('branch', '--show-current') != 'main': sys.exit('versions are made on main')
if git('diff', '--cached', '--name-only') or git('diff', '--name-only', '--', *FILES): sys.exit(f'commit first what is staged, and changes of {", ".join(FILES)}')
older = [number(t[1:]) for t in git('tag', '--list', 'v*').split() if re.fullmatch(r'v\d+\.\d+\.\d+', t)]
if older and max(older) >= number(version): sys.exit(f'there is {".".join(map(str, max(older)))} already')
news = re.search(r'^## Unreleased\n(.*?)(?=^## |\Z)', open('CHANGELOG.md').read(), re.M | re.S)
if not news or not news[1].strip(): sys.exit('CHANGELOG.md says nothing under `## Unreleased`')
print(f'{tag}:\n{news[1].strip()}\n')
others = git('diff', '--name-only')
if others: print(f'Not a part of it, as nobody committed them:\n{others}\n')

if run.is_done('HEAD'): print('ci/run.py was all right for these files already')
elif not is_try and subprocess.run(['ci/run.py', '--commit']).returncode: sys.exit('no version, as something is wrong')
change('Cargo.toml', r'^version = ".*"', f'version = "{version}"')
change('Cargo.lock', r'(name = "eciton"\nversion = )".*"', rf'\1"{version}"')
change('CHANGELOG.md', r'^## Unreleased\n', f'## Unreleased\n\n## {version} - {datetime.date.today()}\n')
before = '.'.join(map(str, max(older))) if older else '0.0.0'
line = lambda v: v.rpartition('.')[0]
for file in NAMED: change(file, rf'(eciton:|eciton-|eciton = "|eciton |ECITON_VERSION=|ECITON_VERSION:-|Install ){re.escape(line(before))}(\.\d+)?\b', lambda m: m[1] + (version if m[2] else line(version)), 0)
if is_try: sys.exit()

git('add', '--', *FILES)
# What else the message has to say, if anything.
note = os.environ.get('RELEASE_NOTE', '')
git('commit', '-m', f'Eciton {version}', *(['-m', note] if note else []))
git('tag', '-a', tag, '-m', f'Eciton {version}')

# From the commit alone, so whoever has the number knows what is in it.
copy = os.path.join(HOME, 'target', 'dist', 'copy')
shutil.rmtree(copy, ignore_errors=True)
os.makedirs(copy)
subprocess.run(f'git archive {tag} | tar -xm -C "{copy}"', shell=True, check=True)
env = {**os.environ, 'CARGO_TARGET_DIR': os.path.join(HOME, 'target', 'ci'), 'ECITON_COMMIT': git('rev-parse', '--short', 'HEAD')}
subprocess.run(['cargo', 'build', '--release', '--locked', '--bin', 'eciton'], cwd=copy, env=env, check=True)
both = []
for what in runtimes.BUILDS:
    subprocess.run(['cargo', 'build', '--locked', *what], cwd=copy, env=env, check=True)
    both.append(runtimes.packed('target/ci/slim/eciton-rt'))
shutil.rmtree(copy)
name = f'eciton-{version}-{platform.machine()}-linux'
out = os.path.join('target', 'dist', name)
subprocess.run(['strip', '-o', out, 'target/ci/release/eciton'], check=True)
runtimes.add(out, *both)
open(out + '.sha256', 'w').write(f'{hashlib.sha256(open(out, "rb").read()).hexdigest()}  {name}\n')
shelf = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'eciton', version)
os.makedirs(shelf, exist_ok=True)
shutil.copy2(out, shelf + '/eciton.new')
os.replace(shelf + '/eciton.new', shelf + '/eciton')
print(subprocess.run([shelf + '/eciton', 'version'], check=True, capture_output=True, text=True).stdout.strip())
print(f'{out}  {os.path.getsize(out) / 1e6:.1f} MB\n\nTo publish it: git push origin main {tag}\nThen the files to download, which every version has: git switch --detach {tag} && ci/publish.py {version}')
