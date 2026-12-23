package rt

import (
	"fmt"
	"io"
	"os"
	"runtime/debug"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

const (
	// MailboxSize is how many messages wait before senders have to.
	MailboxSize = 16
	// CallLimit is how long a call waits, unless it says otherwise.
	CallLimit Millis = 5000

	defaultDepth = 250_000
	maxStack     = 4 << 30
	defaultGrace = 5 * time.Second
)

// Options change how a program runs. The zero value is what compiled programs use.
type Options struct {
	Out io.Writer // what the program prints; standard output if nil
	Log io.Writer // crashes and restarts; standard error if nil
	// MaxDepth is how deep calls may go before the actor crashes.
	MaxDepth int
	// Grace is how long a supervisor waits for an actor it stops. After that the
	// actor is left behind: it ends as soon as it notices, and nobody hears it.
	Grace time.Duration
}

// System is one running program.
type System struct {
	opts Options

	outMu  sync.Mutex // also orders output with the end of the program
	closed bool

	// running counts tasks that can still do something by themselves: they run,
	// they were woken, or they wait with a time limit. At zero nothing will ever
	// happen again.
	running    atomic.Int64
	mainAsleep atomic.Bool

	names  names
	actors atomic.Int64

	// lives guards who watches whom. It is taken before the lock of an actor.
	lives sync.Mutex

	allMu sync.Mutex
	all   *Proc // every task that has not ended, as a linked list

	once sync.Once
	done chan struct{}
	code int
}

// Main runs a compiled program and ends the process with its exit code.
func Main(main func(*Proc)) {
	os.Exit(start(main, Options{}).code)
}

// Run runs a program inside this process and returns its exit code. What still
// runs when main is done is cut off.
func Run(main func(*Proc), opts Options) int {
	s := start(main, opts)
	s.allMu.Lock()
	defer s.allMu.Unlock()
	for p := s.all; p != nil; p = p.next {
		p.abandon()
	}
	return s.code
}

func start(main func(*Proc), opts Options) *System {
	if opts.Out == nil {
		opts.Out = os.Stdout
	}
	if opts.Log == nil {
		opts.Log = os.Stderr
	}
	if opts.MaxDepth == 0 {
		opts.MaxDepth = defaultDepth
	}
	if opts.Grace == 0 {
		opts.Grace = defaultGrace
	}
	debug.SetMaxStack(maxStack)
	s := &System{opts: opts, done: make(chan struct{})}
	s.names.init()
	a := s.newActor(&Spec{name: "main", kind: kindMain, run: main})
	a.start(nil)
	// The timer keeps Go from calling a service that waits for work a deadlock.
	awake := time.NewTicker(time.Hour)
	defer awake.Stop()
	for {
		select {
		case <-s.done:
			return s
		case <-awake.C:
		}
	}
}

// finish ends the program. Only the first call counts.
func (s *System) finish(code int, problem string) {
	s.once.Do(func() {
		s.outMu.Lock()
		if problem != "" {
			fmt.Fprintln(s.opts.Log, problem)
		}
		s.closed = true
		s.outMu.Unlock()
		s.code = code
		close(s.done)
	})
}

func (s *System) write(w io.Writer, line string) {
	s.outMu.Lock()
	defer s.outMu.Unlock()
	if !s.closed {
		io.WriteString(w, line)
	}
}

// Print writes one line to the output of the program.
func (p *Proc) Print(line string) { p.sys.write(p.sys.opts.Out, line+"\n") }

// say reports how a life ended and what was done about it.
func (s *System) say(l *Proc, what string) {
	how := "stopped"
	if l.failed {
		how = "crashed: " + l.reason
	}
	line := fmt.Sprintf("[%s %s. %s]", l.actor.spec.name, how, what)
	if l.where != "" {
		line += " " + l.where
	}
	s.write(s.opts.Log, line+"\n")
}

// rest takes one task out of those that can still do something.
func (s *System) rest() {
	if s.running.Add(-1) > 0 || s.mainAsleep.Load() {
		return
	}
	var b strings.Builder
	b.WriteString("deadlock: every task is waiting and nothing can wake them")
	s.allMu.Lock()
	for p := s.all; p != nil; p = p.next {
		// Servers without work and supervisors are not the reason.
		if p.waitsFor != "" && p.waitsFor != idle {
			fmt.Fprintf(&b, "\n  %s waits for %s", p.actor.spec.name, p.waitsFor)
		}
	}
	s.allMu.Unlock()
	s.finish(1, b.String())
}
