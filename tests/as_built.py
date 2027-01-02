#!/usr/bin/env python3
"""Stands in for `eciton`, and runs programs as others get them: `run` first builds a file with `eciton build`, and then
becomes that. So every test of whole programs also is one of what `eciton build` makes.

    ECITON=target/release/eciton ECITON_TOOL=$PWD/tests/as_built.py cargo test --release --test run
"""
import os, re, subprocess, sys, tempfile

real, args = os.environ['ECITON'], sys.argv[1:]
flags = []
while args[:1] == ['run'] and args[1:] and args[1].startswith('--'): flags.append(args.pop(1))
# The compiler itself does these.
if args[:1] != ['run'] or any(not f.startswith('--threads=') for f in flags): os.execv(real, [real, *sys.argv[1:]])

folder = tempfile.mkdtemp(prefix='eciton-as-built-')
file = os.path.join(folder, 'program')
done = subprocess.run([real, 'build', *(args[1:2] or ['.']), file], capture_output=True, text=True)
if done.returncode or not os.path.exists(file):
    # It says itself why it does not work.
    os.rmdir(folder)
    os.execv(real, [real, *sys.argv[1:]])
# Only who builds needs to know that.
sys.stderr.write(''.join(l for l in done.stderr.splitlines(True) if not l.endswith('as eciton.local.toml says\n')))
sys.stderr.flush()
# Nobody has to clear it away, whatever ends the program.
program = os.open(file, os.O_RDONLY)
os.remove(file)
os.rmdir(folder)
for f in flags: os.environ['ECITON_THREADS'] = f.split('=')[1]
os.environ.pop('ECITON')
os.environ.pop('ECITON_TOOL', None)
os.execve(program, ['program', *args[2:]], os.environ)
