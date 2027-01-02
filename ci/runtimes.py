"""The two runtimes that `eciton build` puts in front of programs, and how they get into `eciton`. See src/bundle.rs."""
import gzip, struct

# What cargo has to build, one after the other, as both have the same name.
BUILDS = [['--profile', 'slim', '--bin', 'eciton-rt'], ['--profile', 'slim', '--bin', 'eciton-rt', '--features', 'small']]


def packed(file):
    with open(file, 'rb') as f: return gzip.compress(f.read(), 9, mtime=0)


def add(eciton, whole, small):
    """Puts the packed ones behind an Eciton, which is stripped already."""
    with open(eciton, 'ab') as f: f.write(whole + small + struct.pack('<QQ', len(whole), len(small)) + b'eciton runtime 1')
