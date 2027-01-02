#!/usr/bin/env python3
"""Lets actors end in the middle of everything, and looks whether memory stays behind. Whoever ends does so where
it stands, and nobody clears its stack, so what only stood there is lost (see `hold` in `src/rt/actors.rs`).

    tests/leaks/run.py target/release/eciton [names,... or 1/4]      what grows with every round, and where that was made

Needs a C compiler and addr2line. Timers that wait for 30 seconds are left out; REST=31 waits for them instead.
"""
import subprocess,socket,ssl,sys,os,time,signal,collections,threading,re,tempfile,shutil
eciton=sys.argv[1]; want=sys.argv[2] if len(sys.argv)>2 else ''; TLS=os.environ.get('TLS')
here=os.path.dirname(os.path.abspath(__file__)); eciton=os.path.abspath(eciton); d=tempfile.mkdtemp(prefix='leak-'); 
shim=os.path.join(d,'count.so')
def free_port():
    # Others have those below and above, see `free_port` in tests/cluster.rs. Parts that run side by side are far apart.
    for n in range(6000):
        port=20000+(os.getpid()*97+n)%6000
        with socket.socket() as s:
            s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
            try: s.bind(('127.0.0.1',port)); return port
            except OSError: pass
    sys.exit('no port is free')
port=free_port()
subprocess.run(['cc','-O2','-shared','-fPIC','-o',shim,here+'/count.c','-lpthread'],check=True); code=os.path.join(d,'many.etn'); open(code,'w').write(open(here+'/many.etn').read().replace('18741',str(port)))
env={**os.environ,'LD_PRELOAD':shim,'LEAKS':d+'/dump','LOG_LEVEL':'error'}
p=subprocess.Popen([eciton,'run','--threads=2',code],env=env,cwd=os.path.join(here,'../..'),stdout=subprocess.DEVNULL,stderr=open(d+'/said','w'))
def conn():
    s=socket.create_connection(('127.0.0.1',port),timeout=60)
    if TLS: c=ssl._create_unverified_context(); s=c.wrap_socket(s)
    return s
# To compile it takes more than a second of work, and next to many others that can be a minute.
began=time.time()
while True:
    try: conn().close(); break
    except OSError as e: why=e
    if p.poll() is not None or time.time()-began>300:
        state='still runs' if p.poll() is None else f'ended with {p.poll()}'
        p.kill(); p.wait(); sys.exit(f'the server does not listen on {port} after {time.time()-began:.0f} s ({why}), and {state}: '+open(d+'/said').read()[-2000:])
    time.sleep(.1)
def req(path,more='',body=b'',m='GET'): return f'{m} {path} HTTP/1.1\r\nhost: a\r\n{more}\r\n'.encode()+body
WS='upgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n'
def ask(path):
    s=conn(); s.settimeout(100); s.sendall(req(path,'connection: close\r\n')); o=b''
    while (x:=s.recv(65536)): o+=x
    s.close(); return o
def rst(s):
    if not TLS: s.setsockopt(socket.SOL_SOCKET,socket.SO_LINGER,b'\1\0\0\0\0\0\0\0')
    s.close()
def ws(path='/ws',end='bye',talk=False):
    s=conn(); s.sendall(req(path,WS)); s.recv(999)
    if talk: s.sendall(b'\x81\x82\0\0\0\0hi'); s.recv(9)
    if end=='bye': s.sendall(b'\x88\x82\0\0\0\0\x03\xe8'); s.recv(9)
    if end=='bad': s.sendall(b'\xff\x82\0\0\0\0\x03\xe8'); s.recv(9)
    (rst if end=='rst' else type(s).close)(s)
def cut(raw,reads=1,end=rst):
    s=conn(); s.sendall(raw)
    for _ in range(reads): s.recv(3000)
    end(s)
def hello():
    s=socket.create_connection(('127.0.0.1',port)); s.sendall(b'\x16\x03\x01nonsense'); s.close()
R={'ws_bye':lambda:ws(),'ws_talk_bye':lambda:ws(talk=True),'ws_cut':lambda:ws(end='cut'),'ws_rst':lambda:ws(end='rst',talk=True),'ws_bad':lambda:ws(end='bad'),'ws_hears':lambda:ws('/hears'),
'stream_cut':lambda:cut(req('/stream'),2),'events_cut':lambda:cut(req('/events'),1),'plain':lambda:cut(req('/big','connection: close\r\n'),1,lambda s:s.close()),'big_cut':lambda:cut(req('/big'),1),
'body_cut':lambda:cut(req('/body','content-length: 50000\r\n',b'x'*20000,'POST'),0),'body':lambda:cut(req('/body','content-length: 5000\r\n',b'x'*5000,'POST'),1),'body_big':lambda:cut(req('/body','content-length: 99999999\r\n',b'x'*5000,'POST'),0),
'route_crash':lambda:cut(req('/crash'),1),'bad_request':lambda:cut(b'GET nonsense\r\n\r\n',1),'half_request':lambda:cut(b'GET / HTTP/1.1\r\nhost: a\r\nx: '+b'y'*500,0),'ws_refused':lambda:cut(req('/big',WS),1),'hello':hello}
I=re.findall(r'^    "(\w+)" ->',open(code).read(),re.M)
def do(name,n):
    if name in R:
        def w(k):
            for _ in range(k):
                try: R[name]()
                except OSError: pass
        t=[threading.Thread(target=w,args=(n//4,)) for _ in range(4)]; [x.start() for x in t]; [x.join() for x in t]
    else:
        o=ask(f'/go/{name}/{n}')
        if b'Ok(' not in o: print('   ',name,'says',o[-200:])
c=0
def dump():
    global c
    ask('/nothing'); time.sleep(float(os.environ.get('REST','.5'))); os.kill(p.pid,signal.SIGUSR2); f=f'{d}/dump.{c}'; c+=1
    while not os.path.exists(f): time.sleep(.02)
    L=open(f).read().splitlines(); by=collections.defaultdict(lambda:[0,0])
    for l in L[1:]:
        n,_,at=l.partition(' '); b=by[at]; b[0]+=1; b[1]+=int(n)
    return int(L[0].split()[0]),by
def chosen():
    # `2/4` is the second of four parts, so they can run side by side.
    if m:=re.fullmatch(r'(\d)/(\d)',want): return (list(R)+I)[int(m[1])-1::int(m[2])]
    return [x for x in list(R)+I if not want or x in want.split(',')]
maps=open(f'/proc/{p.pid}/maps').read().splitlines()
exe=os.path.realpath(eciton); base=int([l for l in maps if l.endswith((exe,'/program (deleted)'))][0].split('-')[0],16)
# What `tests/as_built.py` starts begins with this one, which still has its names.
if 'ECITON' in os.environ: exe=os.path.join(os.path.dirname(os.environ['ECITON']),'eciton-rt')
cache={}
def names(at):
    a=[int(x,16)-base for x in at.split()]; a=[x for x in a if 0<x<1<<28]
    if not a: return '?'
    k=tuple(a)
    if k not in cache:
        o=subprocess.run(['addr2line','-Cfsi','-e',exe]+[hex(x-1) for x in a],capture_output=True,text=True).stdout.splitlines()
        f=[(re.sub(r'<.*','',o[i]) if o[i].startswith('<') else o[i],o[i+1]) for i in range(0,len(o)-1,2)]
        own=[f'{n.split("::")[-1]}@{w.split(" ")[0]}' for n,w in f if re.match(r'(actors|websocket|http2?|client|heap|far|net|topics|library|traces|tls|log|metrics|world|text|values|table|stack|list|map|server|lower)\.rs',w)]
        cache[k]=' < '.join(own[:7]) or ' < '.join(n for n,_ in f[:5])
    return cache[k]
REAL='REST' in os.environ
bad=0; N=int(os.environ.get('N','400'))
def grown(x,y):
    return sorted(((y[k][1]-x[k][1],y[k][0]-x[k][0],k) for k in y if (y[k][0]-x.get(k,(0,0))[0]>=N*.3 or y[k][1]-x.get(k,(0,0))[1]>=N*20) and (REAL or 'send_at@' not in names(k))),reverse=True)
try:
    for name in chosen():
        t=time.time(); do(name,N); a,x=dump(); do(name,N); b,y=dump()
        g=grown(x,y)
        # Threads that help live for 5 seconds after their work, and how many there are is by chance.
        if g and not REAL: time.sleep(6); b,y=dump(); g=grown(x,y)
        if g and all(q<N*.3 for _,q,_ in g):
            # Something that is there once got larger, as tables do now and then. If it stays behind, it does so again.
            do(name,N); time.sleep(0 if REAL else 6); _,z=dump(); g=[(z[k][1]-y[k][1],q,k) for _,q,k in g if k in z and z[k][1]-y[k][1]>=N*20]
        print(f'{name:14} {(b-a)/N:8.1f} bytes each',f'{time.time()-t:.1f}s','' if not g else 'LEAK',flush=True)
        for s,q,k in g[:6]: print(f'      {q:5} x {s//max(q,1):6}  {names(k)[:330]}')
        bad+=bool(g)
        if p.poll() is not None: print('it ended',p.returncode); bad+=1; break
finally: p.kill(); p.wait(); shutil.rmtree(d)
if bad: sys.exit(f'{bad} leave memory behind')
print('nothing stays')
