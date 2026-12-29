#!/usr/bin/env python3
"""Puts a version that is on GitHub already as a tag under Releases, with files to download.

    ci/publish.py 0.5.0 --try     makes the files, and says what it would do
    ci/publish.py 0.5.0           needs `gh`, logged in as somebody who may do that
    ci/publish.py 0.5.0 x86_64-linux aarch64-linux      also for ARM

First come ci/release.py and `git push`. The files are those of ci/dist.py, for x86-64 if
nothing else is said, and nothing goes out that does not pass the tests of whole programs. Each is a
.tar.gz with the program, the licenses and the README, and beside it is its SHA-256.
"""
import hashlib, os, re, subprocess, sys, tarfile

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(HOME)
SYSTEMS = ['x86_64-linux', 'aarch64-linux']
args = [a for a in sys.argv[1:] if a != '--try']
if not args or not re.fullmatch(r'\d+\.\d+\.\d+', args[0]) or set(args[1:]) - set(SYSTEMS): sys.exit(__doc__)
version, tag = args[0], 'v' + args[0]


def said(*command): return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


if said('git', 'rev-parse', 'HEAD') != said('git', 'rev-parse', tag + '^{commit}'): sys.exit(f'this is not {tag}: git switch --detach {tag}')
if said('git', 'status', '--porcelain'): sys.exit('something here is not committed')
systems = args[1:] or SYSTEMS[:1]
subprocess.run(['ci/dist.py', '--test', *systems], check=True)


def nobodys(entry):
    entry.uid = entry.gid = 0
    entry.uname = entry.gname = 'root'
    return entry


files = []
for system in systems:
    name = f'terium-{version}-{system}'
    out = f'target/dist/{name}.tar.gz'
    with tarfile.open(out, 'w:gz') as tar:
        for file, called in [(f'target/dist/{name}', 'terium'), *((f, f) for f in ['README.md', 'LICENSE-MIT', 'LICENSE-APACHE', 'THIRD-PARTY-LICENSES.txt'])]: tar.add(file, f'{name}/{called}', filter=nobodys)
    open(out + '.sha256', 'w').write(f'{hashlib.sha256(open(out, "rb").read()).hexdigest()}  {name}.tar.gz\n')
    files += [out, out + '.sha256']
    print(f'{out}  {os.path.getsize(out) / 1e6:.1f} MB')

news = re.search(rf'^## {re.escape(version)} .*?\n(.*?)(?=^## |\Z)', open('CHANGELOG.md').read(), re.M | re.S)[1].strip()
# Links in there are paths in the repository.
news = re.sub(r'\]\((docs/[^)]*)\)', rf'](https://github.com/bllyanos/tetramorium-lang/blob/{tag}/\1)', news)
command = ['gh', 'release', 'create', tag, '--repo', 'bllyanos/tetramorium-lang', '--verify-tag', '--prerelease', '--title', f'Tetramorium {version}', '--notes', news, *files]
if '--try' in sys.argv: print('would run:', *command[:4], '...', *files)
elif subprocess.run(command).returncode: sys.exit('GitHub did not take it')
