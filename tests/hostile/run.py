#!/usr/bin/env python3
"""Does to a server what somebody would who wants it to fail, and looks whether it stands. Each of these worked once.

    tests/hostile/run.py target/release/terium [names,...]

A server for each, some of them at the same time. The limits have much room, as other things run along.
"""
import concurrent.futures as cf, os, re, select, socket, ssl, struct, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
TERIUM = os.path.abspath(sys.argv[1])
SECRETS = os.path.join(HERE, '../tls')
FOLDER = tempfile.mkdtemp(prefix='hostile-')
BIG = os.path.join(FOLDER, 'big.bin')
open(BIG, 'wb').write(bytes(3_000_000))
SOURCE = open(os.path.join(HERE, 'server.terium')).read()


def free(port):
    with socket.socket() as s:
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try: s.bind(('127.0.0.1', port))
        except OSError: return False
    return True


class Server:
    def __init__(self, name, number, **env):
        # Others have those below, see `free_port` in tests/cluster.rs.
        self.port = next(p for n in range(100) if free(p := 26000 + (os.getpid() * 97 + n * 100) % 6000 + number * 2) and free(p + 1))
        code, self.log = os.path.join(FOLDER, name + '.terium'), os.path.join(FOLDER, name + '.log')
        open(code, 'w').write(SOURCE.replace('18871', str(self.port)).replace('18872', str(self.port + 1)))
        self.job = subprocess.Popen([TERIUM, 'run', '--threads=2', code], env={**os.environ, 'BIG': BIG, **env}, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(self.log, 'w'))
        while self.job.poll() is None:
            try: return self.connect().close()
            except OSError: time.sleep(0.05)
        raise Exception('the server does not begin: ' + self.said())

    def connect(self, port=None):
        return socket.create_connection(('127.0.0.1', port or self.port), timeout=60)

    def socket(self):
        """A WebSocket."""
        s = self.connect()
        s.sendall(b'GET /socket HTTP/1.1\r\nhost: a\r\nupgrade: websocket\r\nconnection: upgrade\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n')
        assert s.recv(999).startswith(b'HTTP/1.1 101')
        return s

    def said(self): return open(self.log, errors='replace').read()

    def ask(self, path, body=b'', head='', raw=None):
        """The answer to one request, and how long it took."""
        s, start = self.connect(), time.time()
        s.sendall(raw or f'POST {path} HTTP/1.1\r\nhost: a\r\nconnection: close\r\ncontent-length: {len(body)}\r\n{head}\r\n'.encode() + body)
        out = b''
        while piece := s.recv(65536): out += piece
        s.close()
        return out, time.time() - start

    def _of(self, what): return int(re.search(what + r':\s+(\d+)', open(f'/proc/{self.job.pid}/status').read())[1])
    memory = property(lambda self: self._of('VmRSS') // 1024)
    most_memory = property(lambda self: self._of('VmHWM') // 1024)
    threads = property(lambda self: self._of('Threads'))

    @property
    def busy(self):
        f = open(f'/proc/{self.job.pid}/stat').read().split()
        return (int(f[13]) + int(f[14])) / 100

    def end(self):
        if self.job.poll() is not None: raise Exception(f'the server is gone ({self.job.returncode}): {self.said()[-2000:]}')
        out, _ = self.ask('/')
        self.job.kill()
        self.job.wait()
        assert out.startswith(b'HTTP/1.1 200'), out[:200]


def least(what, found, limit): assert found <= limit, f'{what} is {found}, and not at most {limit}'


def yaml(s):
    for text in [b'{&a', b'{&a ', b'{!!str ', b'[&a', b'&a', b'- &a', b'{? &a', b'a: &b\n- *b']: assert b' 200 ' in s.ask('/yaml', text)[0]
    # A long text, and a million times the same one.
    many = b'a: &a "' + b'x' * 900_000 + b'"\nb: [' + b'*a, ' * 60_000 + b'*a]\n'
    out, took = s.ask('/yaml', many)
    assert b'refused' in out, out
    least('memory', s.most_memory, 300)


def json(s):
    before = s.memory
    # Each item is wrong, and saying so takes far more room than the item.
    for path in ["/rows"]:
        out, took = s.ask(path, b'[' + b'0,' * 4_000_000 + b'0]')
        assert b'refused' in out, out
        least('time', took, 10)
    least('memory', s.most_memory, before + 500)


def prices(s):
    out, took = s.ask('/price', b'0.' + b'8000000' * 1_000_000)
    assert b'refused' in out, out
    least('time', took, 5)


def patterns(s):
    for p in [b'(?:(?:(?:(?:(?:(?i){1000}){1000}){1000}){1000}){1000}){1000}', b'(((((a{1000}){1000}){1000}){1000}){1000}){1000}', b'(?:(?:(?:(?i){1000}){1000}){1000}){1000}', b'(?:(?:(?:(?:){1000}){1000}){1000}){1000}', b'\\x{', b'\\u{12']:
        out, took = s.ask('/regex', p)
        assert b'refused' in out or p.startswith(b'(?:(?:(?:(?:)'), (p, out)
        least('time', took, 5)


def logins(s):
    threads, before = s.threads, s.memory
    ss = [s.connect() for _ in range(400)]
    for c in ss: c.sendall(b'GET /login HTTP/1.1\r\nhost: a\r\n\r\n')
    most = 0
    for _ in range(10): most = max(most, s.threads); time.sleep(0.05)
    # Others still get their answers meanwhile.
    least('time', s.ask('/')[1], 5)
    for c in ss: c.close()
    least('threads', most, threads + (os.cpu_count() or 1) + 4)


def log(s):
    s.ask('/crash', b'oh\n[HttpServer crashed: a lie]\x1b[2J')
    time.sleep(0.3)
    lines = [l for l in s.said().splitlines() if 'a lie' in l]
    assert len(lines) == 1 and '\\n[HttpServer' in lines[0] and '\x1b[2J' not in lines[0], s.said()


def chunks(s):
    head = b'POST /body HTTP/1.1\r\nhost: a\r\nconnection: close\r\ntransfer-encoding: chunked\r\n\r\n'
    for body, status in [(b'1\r\na\r\n0\r\n\r\n', 200), (b'1;x=1\r\na\r\n0\r\nsum: 1\r\n\r\n', 200), (b'1;x\ny\r\na\r\n0\r\n\r\n', 400), (b'1;x\ry\r\na\r\n0\r\n\r\n', 400),
                         (b'0\r\nGET / HTTP/1.1\r\n\r\n', 400), (b'0\r\na b: 1\r\n\r\n', 400), (b'0\r\n' + b'a: b\r\n' * 2000 + b'\r\n', 431)]:
        # An `Err` of the body is what the route sees, as it has begun already if the body comes later.
        out, _ = s.ask('', raw=head + body)
        assert out.startswith(b'HTTP/1.1 %d' % status), (body[:40], out[:200])


def pieces(s):
    """Very many very small things in one read."""
    def send(head, unit):
        c, before, n = s.connect(), s.busy, 0
        c.sendall(head)
        # Whoever is refused is not read any more.
        c.settimeout(3)
        try:
            while n < 12 << 20: c.sendall(unit); n += len(unit)
        except OSError: pass
        time.sleep(0.3)
        c.close()
        return s.busy - before
    least('seconds for empty lines', send(b'', b'\r\n' * 32768), 1)
    least('seconds for small chunks', send(b'POST /body HTTP/1.1\r\nhost: a\r\ntransfer-encoding: chunked\r\n\r\n', b'1\r\na\r\n' * 10922), 1)


def opened(s):
    for _ in range(3): assert s.ask('/open')[0].endswith(b'ok')
    before = s.memory
    for _ in range(80): s.ask('/open')
    # It takes up to 9 MB more at first, and then stays there for a million files. If one of these 80,000
    # kept only 200 bytes, that would be 16.
    least('memory', s.memory, before + 10)


def ranges(s):
    size = os.path.getsize(BIG)
    for of, status, length in [(f'0-{2**63 - 1}', 206, size), (f'{size - 5}-{2**63 - 1}', 206, 5), ('0-0', 206, 1), (f'-{2**63 - 1}', 206, size), (f'{2**63 - 1}-', 416, 0), (f'0-{2**70}', 200, size)]:
        out, _ = s.ask('', raw=f'GET /file HTTP/1.1\r\nhost: a\r\nconnection: close\r\nrange: bytes={of}\r\n\r\n'.encode())
        head, _, body = out.partition(b'\r\n\r\n')
        assert head.startswith(b'HTTP/1.1 %d' % status) and (status == 416 or len(body) == length), (of, head[:300], len(body))


def endless(s):
    """Small things without an end, from more connections than there are threads. Everybody else still gets answers."""
    def refused():
        c = s.connect()
        c.sendall(b'GET nonsense\r\n\r\n')
        return c

    def streaming():
        c = s.connect()
        c.sendall(b'GET /stream HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n')
        c.recv(99)
        return c

    def keep_sending(c, unit):
        try:
            while True: c.sendall(unit)
        except OSError: pass

    def keep_reading(c):
        try:
            while c.recv(1 << 20): pass
        except OSError: pass

    for what, begin, unit in [('pings', s.socket, b'\x89\x80\0\0\0\0'), ('pongs', s.socket, b'\x8a\x80\0\0\0\0'), ('nothing', s.socket, b'\0\x80\0\0\0\0'), ('what is refused', refused, b'xxxxxx'), ('more during an answer', streaming, b'xxxxxx')]:
        cs = [begin() for _ in range(4)]
        if what == 'nothing':
            for c in cs: c.sendall(b'\x01\x80\0\0\0\0')
        for c in cs:
            threading.Thread(target=keep_sending, args=(c, unit * 10_000), daemon=True).start()
            threading.Thread(target=keep_reading, args=(c,), daemon=True).start()
        time.sleep(0.3)
        least(f'seconds for an answer next to {what}', max(s.ask('/')[1] for _ in range(10)), 5)
        for c in cs: c.shutdown(socket.SHUT_RDWR); c.close()


def incomplete(s):
    """Requests and messages that never become complete, from very many. The program may have 200 MB, and they a quarter of it."""
    before, cs = s.memory, []
    for i in range(400):
        c = s.socket() if i % 2 else s.connect()
        c.sendall(b'\x81\xff' + struct.pack('>Q', 9_000_000) + bytes(4) if i % 2 else b'POST /body HTTP/1.1\r\nhost: a\r\ncontent-length: 900000\r\n\r\n')
        try: c.sendall(b'x' * 800_000)
        except OSError: pass
        cs.append(c)
        # Small ones still find room.
        if i % 50 == 49: assert s.ask('/body', b'x' * 10_000)[0].startswith(b'HTTP/1.1 200')
    said = b''
    for c in cs:
        c.setblocking(False)
        try: said += c.recv(999)
        except OSError: pass
    assert b'HTTP/1.1 503' in said and b'\x03\xf5there is no room' in said, said[:500]
    # What was given back can still count for a while.
    least('memory', s.memory, before + 180)
    for c in cs: c.close()
    # Everything that was counted for them is free again.
    until = time.time() + 30
    while not s.ask('/body', b'x' * 900_000)[0].startswith(b'HTTP/1.1 200'): assert time.time() < until; time.sleep(0.2)


def remembered(s):
    """One long message each, and then silence."""
    before, cs = s.memory, [s.socket() for _ in range(40)]
    for c in cs:
        c.sendall(b'\x81\xff' + struct.pack('>Q', 9_000_000) + bytes(4) + b'x' * 9_000_000)
        assert c.recv(99)
    time.sleep(3)
    least('memory', s.memory, before + 150)


def silent_reader(s):
    """Asks over HTTP/2 again and again, and never reads an answer."""
    before = s.memory
    c = socket.socket()
    c.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4096)
    c.connect(('127.0.0.1', s.port))
    c.sendall(b'PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n' + bytes([0, 0, 0, 4, 0, 0, 0, 0, 0]))
    # HEAD of a path that makes no sense, so the server itself says 400.
    head, stream = bytes([0x02, 4]) + b'HEAD' + b'\x86' + bytes([0x04, 1]) + b'x' + bytes([0x01, 1]) + b'a', 1
    c.setblocking(False)
    until, waiting = time.time() + 5, b''
    while time.time() < until:
        if not waiting:
            waiting = b''.join(len(head).to_bytes(3, 'big') + bytes([1, 5]) + n.to_bytes(4, 'big') + head for n in range(stream, stream + 4000, 2))
            stream += 4000
        if not select.select([], [c], [], 0.5)[1]: continue
        try: waiting = waiting[c.send(waiting):]
        except BlockingIOError: pass
        except OSError: break
    least('memory', s.memory, before + 30)


def handshakes(s):
    """Over TLS: what is none, halves of a beginning, very small pieces, and thousands who hang up. Others go on."""
    out = ssl.MemoryBIO()
    context = ssl.create_default_context(cafile=os.path.join(SECRETS, 'ca.pem'))
    context.verify_flags &= ~ssl.VERIFY_X509_STRICT # the certificate for the tests is a plain one
    try: context.wrap_bio(ssl.MemoryBIO(), out, server_hostname='localhost').do_handshake()
    except ssl.SSLWantReadError: hello = out.read()

    def asks():
        start = time.time()
        with context.wrap_socket(s.connect(s.port + 1), server_hostname='localhost') as c:
            c.sendall(b'GET / HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n')
            assert c.recv(999).startswith(b'HTTP/1.1 200')
        return time.time() - start

    asks()
    before, held = s.memory, []
    for i in range(300):
        c = s.connect(s.port + 1)
        # A record that says it has 16 KB, and a message in there that says it has 16 MB.
        c.sendall([hello[:1 + i % len(hello)], b'\x16\x03\x01\x40\x00\x01\xff\xff\xff' + bytes(9000), hello[:-1]][i % 3])
        held.append(c)
    slowest = asks()

    def bad(i):
        c = s.connect(s.port + 1)
        try:
            c.sendall([os.urandom(3000), b'GET / HTTP/1.1\r\nhost: a\r\n\r\n', hello, hello + os.urandom(500), b'\x16\x03\x01\x00\x00' * 2000][i % 5])
            if i % 5 != 2:
                while c.recv(65536): pass
        except ConnectionError: pass
        c.close()

    busy = s.busy
    with cf.ThreadPoolExecutor(20) as pool:
        all = [pool.submit(bad, i) for i in range(3000)]
        while not all[-1].done(): slowest = max(slowest, asks())
        for f in all: f.result()
    least('seconds for one who asks properly', slowest, 5)
    least('CPU seconds for 3000 of them', s.busy - busy, 15)
    # One byte in each record.
    with context.wrap_socket(s.connect(s.port + 1), server_hostname='localhost') as c:
        for b in b'GET / HTTP/1.1\r\nhost: a\r\nconnection: close\r\nx: ' + b'a' * 5000 + b'\r\n\r\n': c.sendall(bytes([b]))
        assert c.recv(999).startswith(b'HTTP/1.1 200')
    least('memory', s.memory, before + 60)
    asks()
    # Those who never went on are not kept.
    held[0].settimeout(60)
    for c in held:
        try:
            while c.recv(999): pass
        except ConnectionError: pass


def crowd(s):
    """40 may be here, and 20 of them from one address."""
    time.sleep(0.2)
    ss = [s.connect() for _ in range(20)]
    time.sleep(0.3)
    out, _ = s.ask('/')
    assert out.startswith(b'HTTP/1.1 503') and b'connection: close' in out, out
    time.sleep(0.2)
    # Those who are here go on.
    ss[0].sendall(b'GET / HTTP/1.1\r\nhost: a\r\n\r\n')
    assert ss[0].recv(999).startswith(b'HTTP/1.1 200')
    for c in ss: c.close()
    time.sleep(0.5)
    # None of the places got lost.
    for _ in range(3):
        ss = [s.connect() for _ in range(19)]
        for c in ss: c.sendall(b'GET / HTTP/1.1\r\nhost: a\r\n\r\n'); assert c.recv(999).startswith(b'HTTP/1.1 200')
        for c in ss: c.close()
        time.sleep(0.5)
    assert s.said().count('connections are refused') == 1, s.said()


def strangers(s):
    """At the port of a cluster: a greeting that never ends, byte by byte."""
    ss, gone = [], 0
    for _ in range(300):
        c = s.connect(s.port + 1)
        ss.append(c)
        try: c.sendall(b'\x16\x03\x01\x40\x00\x01\x00\x3f\xfc\x03\x03')
        except OSError: pass
    least('threads', s.threads, 60)
    for _ in range(14):
        time.sleep(0.5)
        for c in list(ss):
            try: c.sendall(b'\0')
            except OSError: ss.remove(c); gone += 1
    assert not ss, f'{len(ss)} are still there after 7 seconds'


ALL = {f.__name__: (f, env) for f, env in [(yaml, {}), (json, {}), (prices, {}), (patterns, {}), (logins, {}), (log, {}), (chunks, {}), (pieces, {}), (opened, {}), (ranges, {}), (silent_reader, {}), (endless, {}), (incomplete, {'TERIUM_MEMORY': '200000000'}), (remembered, {}), (handshakes, {'SECRETS': SECRETS}), (crowd, {'LIMIT': '1'}), (strangers, {'CLUSTER': '1'})]}


def run(name):
    f, env = ALL[name]
    s, start = None, time.time()
    try:
        s = Server(name, list(ALL).index(name), **env)
        f(s)
        s.end()
        print(f'ok     {name:<14} {time.time() - start:5.1f} s', flush=True)
        return True
    except Exception as e:
        print(f'WRONG  {name:<14} {type(e).__name__}: {e}', flush=True)
        return False
    finally:
        if s and s.job.poll() is None: s.job.kill()


names = sys.argv[2].split(',') if len(sys.argv) > 2 else list(ALL)
with cf.ThreadPoolExecutor(3) as pool: is_right = all(list(pool.map(run, names)))
sys.exit(not is_right)
