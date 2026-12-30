#!/usr/bin/env python3
"""Makes the image `eciton:<version>` for Docker, out of the last version in `target/dist`.

    ci/image.py                    eciton:0.2.0 and eciton:0.2, for this computer
    ci/image.py --install          first makes the version with ci/dist.py, if it is not there

It is for building programs. Those run in a small image without it, see "In Docker" in
docs/guide/production.md. It stays on this computer: `docker save eciton:0.2.0 | ssh somewhere docker load`
takes it to another one.
"""
import os, platform, re, subprocess, sys

HOME = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
version = re.search(r'^version = "(.*)"', open(os.path.join(HOME, 'Cargo.toml')).read(), re.M)[1]
if set(sys.argv[1:]) - {'--install'}: sys.exit(__doc__)
name = f'eciton-{version}-{platform.machine()}-linux'
file = os.path.join(HOME, 'target', 'dist', name)
if '--install' in sys.argv and not os.path.exists(file): subprocess.run([os.path.join(HOME, 'ci', 'dist.py'), '--install', f'{platform.machine()}-linux'], check=True)
if not os.path.exists(file): sys.exit(f'there is no target/dist/{name}. ci/image.py --install makes it')

# Git brings the packages, and the others are what a program needs too.
TEXT = f'''
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates git openssh-client tzdata && rm -rf /var/lib/apt/lists/*
COPY {name} /usr/local/bin/eciton
WORKDIR /app
ENTRYPOINT ["eciton"]
'''
tags = [f'eciton:{version}', f'eciton:{version.rpartition(".")[0]}']
subprocess.run(['docker', 'build', '--quiet', *(x for t in tags for x in ('--tag', t)), '-f', '-', os.path.dirname(file)], input=TEXT, text=True, check=True, stdout=subprocess.DEVNULL)
print(*tags, subprocess.run(['docker', 'run', '--rm', tags[0], 'version'], check=True, capture_output=True, text=True).stdout.strip())
