package rt

import (
	"math"
	"sync"
	"sync/atomic"
	"time"
)

// Millis is a time in milliseconds.
type Millis int64

// Infinity is a time that never ends.
const Infinity Millis = math.MaxInt64

// until is the moment a time from now is over. Zero means never.
func (ms Millis) until() time.Time {
	if ms >= Millis(math.MaxInt64/int64(time.Millisecond)) {
		return time.Time{}
	}
	return time.Now().Add(time.Duration(max(ms, 0)) * time.Millisecond)
}

func over(until time.Time) bool { return !until.IsZero() && !time.Now().Before(until) }

// How a life ended if it did not crash.
const (
	Normal   = "normal"
	Shutdown = "shutdown"
)

// Whether a task was told to end.
const (
	goOn     = iota
	endSoon  // at the next check; what was put off with defer still runs
	endAtAll // nobody waits for it any more, so not even that
)

// Where a task is with parking.
const (
	awake = iota
	parked
	parkedUntil // has a time limit, so it still counts as running
	woken
)

// How far a life is, for the supervisor that waits for its end.
const (
	living = iota
	ending
	ended
	leftBehind
)

const idle = "work"

// Proc is one life of an actor, or of main. Compiled functions pass it along as
// their first argument. Its methods are only for the task itself.
type Proc struct {
	sys   *System
	actor *Actor
	boss  *Proc // the life of its supervisor

	depth     int64
	limit     atomic.Int64 // how deep calls may go; below zero after an order to end, so Enter looks only once
	deferring int          // inside code that was put off with defer
	exiting   bool         // unwinding because it was told to end

	order      atomic.Int32 // goOn, endSoon or endAtAll
	ordered    atomic.Bool
	orderText  string // why, set before order
	orderFails bool

	state    atomic.Int32
	wake     chan struct{}
	timer    *time.Timer
	waitsFor string

	queued  bool // in the queue of a full mailbox; guarded by that actor
	serving atomic.Pointer[reply]

	ready  atomic.Bool // its first state is there
	fate   atomic.Int32
	reason string
	failed bool
	where  string

	// Guarded by System.lives.
	announced bool
	watchers  map[*watch]struct{}
	watching  map[*watch]struct{}
	links     map[*Proc]struct{}

	// Only for supervisors.
	eventsMu sync.Mutex
	events   []*Proc
	decided  bool    // its supervisor dealt with its end; only the supervisor uses this
	over     []*Proc // lives that ended along with this one

	prev, next *Proc // System.all
}

// ---- called by compiled code all the time

// Enter begins a call. It counts how deep calls go and looks for an order to end.
func (p *Proc) Enter() {
	p.depth++
	if p.depth > p.limit.Load() {
		p.enterSlow()
	}
}

// Leave ends a call. A crash needs no Leave, as it always ends the actor.
func (p *Proc) Leave() { p.depth-- }

// Check stands in every loop, so an actor can be stopped there.
func (p *Proc) Check() {
	if p.order.Load() != goOn {
		p.checkSlow()
	}
}

//go:noinline
func (p *Proc) enterSlow() {
	p.checkSlow()
	if most := p.sys.opts.MaxDepth; p.depth > int64(most) {
		Panic("stack overflow: more than %d nested calls", most)
	}
}

//go:noinline
func (p *Proc) checkSlow() {
	if p.mustEnd() {
		p.exiting = true
		panic(exitSignal{})
	}
}

func (p *Proc) mustEnd() bool {
	order := p.order.Load()
	return order == endAtAll || order == endSoon && p.deferring == 0
}

// Later is `defer`. Write `defer p.Later(f)()`: f runs whichever way the
// function ends, also if the actor crashes or is stopped.
func (p *Proc) Later(f func()) func() {
	depth := p.depth
	return func() {
		if p.order.Load() == endAtAll {
			return
		}
		deeper := p.depth
		p.depth = depth // after an overflow there has to be room again
		p.deferring++
		defer func() { p.deferring--; p.depth = deeper }()
		f()
	}
}

// Stop ends the actor as if its work was done.
func (p *Proc) Stop() { panic(stopSignal{}) }

// Sleep waits this long, or forever with Infinity.
func (p *Proc) Sleep(ms Millis) {
	until := ms.until()
	if until.IsZero() && p.actor.spec.kind == kindMain {
		// A service: from here on, waiting for work is no deadlock.
		p.sys.mainAsleep.Store(true)
		defer p.sys.mainAsleep.Store(false)
	}
	for p.Check(); !over(until); p.Check() {
		p.park(until, "the end of time")
	}
}

// ---- waiting

// park waits until somebody calls unpark, or until the time is over. It may also
// come back without a reason, so it always stands in a loop that looks again.
//
// A task without a time limit no longer counts as running. Whoever wakes it
// counts it again before going on, so the count only reaches zero when nobody
// is left who could wake anybody.
func (p *Proc) park(until time.Time, what string) {
	p.waitsFor = what
	how := int32(parked)
	if !until.IsZero() {
		how = parkedUntil
	}
	if p.state.CompareAndSwap(awake, how) {
		if how == parked {
			p.sys.rest()
			<-p.wake
		} else {
			if p.timer == nil {
				p.timer = time.NewTimer(time.Until(until))
			} else {
				p.timer.Reset(time.Until(until))
			}
			select {
			case <-p.wake:
				p.timer.Stop()
			case <-p.timer.C:
				if !p.state.CompareAndSwap(parkedUntil, awake) {
					<-p.wake
				}
			}
		}
	}
	p.state.Store(awake)
}

// unpark wakes a task, or keeps it from falling asleep the next time.
func (p *Proc) unpark() {
	switch p.state.Swap(woken) {
	case parked:
		p.sys.running.Add(1)
		p.wake <- struct{}{}
	case parkedUntil:
		p.wake <- struct{}{}
	}
}

// ---- beginning and ending

// tellToEnd asks a life to end. The first reason counts.
func (p *Proc) tellToEnd(why string, fails bool) {
	if p.ordered.CompareAndSwap(false, true) {
		p.orderText, p.orderFails = why, fails
		p.order.CompareAndSwap(goOn, endSoon)
		p.limit.Store(-1)
		p.unpark()
	}
}

func (p *Proc) abandon() {
	p.order.Store(endAtAll)
	p.limit.Store(-1)
	p.unpark()
}

func (s *System) add(p *Proc) {
	s.running.Add(1)
	s.allMu.Lock()
	defer s.allMu.Unlock()
	if p.next = s.all; p.next != nil {
		p.next.prev = p
	}
	s.all = p
}

func (s *System) drop(p *Proc) {
	s.allMu.Lock()
	if p.prev != nil {
		p.prev.next = p.next
	} else {
		s.all = p.next
	}
	if p.next != nil {
		p.next.prev = p.prev
	}
	s.allMu.Unlock()
	s.rest()
}

func (p *Proc) live() {
	defer p.end()
	p.actor.spec.run(p)
}

// end runs deferred at the bottom of every goroutine.
func (p *Proc) end() {
	value := recover()
	defer p.sys.drop(p)
	if p.order.Load() == endAtAll {
		return // its supervisor went on without it, or the program is over
	}
	var reason, where string
	var failed bool
	if p.exiting {
		reason, failed = p.orderText, p.orderFails
	} else {
		reason, failed, where = howItEnded(value)
	}
	if !p.fate.CompareAndSwap(living, ending) {
		return // its supervisor went on without it
	}
	p.reason, p.failed, p.where = reason, failed, where
	a := p.actor
	a.undecided(p)
	p.fate.Store(ended)
	switch {
	case a.spec.kind != kindActor && p.failed:
		text := a.spec.name + " crashed: " + p.reason
		if p.where != "" {
			text += "\n  at " + p.where
		}
		p.sys.finish(1, text)
	case a.spec.kind == kindMain:
		p.sys.finish(0, "")
	case p.boss != nil:
		p.boss.eventsMu.Lock()
		p.boss.events = append(p.boss.events, p)
		p.boss.eventsMu.Unlock()
		p.boss.unpark()
	default:
		if p.failed {
			p.sys.say(p, "Stopped")
		}
		a.gone(p)
		p.announce()
	}
}
