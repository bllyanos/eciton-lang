package rt

import (
	"fmt"
	"slices"
	"strings"
	"time"
)

// Strategy says who starts again along with an actor that ended.
type Strategy uint8

const (
	One  Strategy = iota // only that one
	All                  // all of them
	Rest                 // that one and those listed after it
)

// Restart says when an actor is worth starting again.
type Restart uint8

const (
	Always Restart = iota
	OnCrash
	Never
)

func (r Restart) again(l *Proc) bool { return r == Always || r == OnCrash && l.failed }

// Child is one line of a supervisor.
type Child struct {
	Spec    *Spec
	As      Address // the zero Address if it has none
	Restart Restart
}

// Limit is how many restarts are too many: more than Count in Per milliseconds.
type Limit struct {
	Count int
	Per   Millis
}

// DefaultLimit holds unless a supervisor says otherwise.
var DefaultLimit = Limit{3, 5000}

type supSpec struct {
	strategy Strategy
	limit    Limit
	children []Child
}

// Supervisor describes an actor that starts others and decides what follows when they end.
func Supervisor(name string, strategy Strategy, limit Limit, children ...Child) *Spec {
	s := &Spec{name: name, sup: &supSpec{strategy, limit, children}}
	s.run = func(p *Proc) { p.actor.supervise(p) }
	return s
}

func (p *Proc) isReady() {
	p.ready.Store(true)
	if p.boss != nil {
		p.boss.unpark()
	}
}

func (a *Actor) supervise(p *Proc) {
	defer a.stopAll(p)
	// Those who joined the last life of this supervisor do not come back. Some
	// may have joined this one already.
	var static, kids, left []*Actor
	a.mu.Lock()
	for _, k := range a.kids {
		if !k.dynamic {
			static = append(static, k)
		} else if k.lastLife().boss != p {
			left = append(left, k)
			continue
		}
		kids = append(kids, k)
	}
	a.kids = kids
	a.mu.Unlock()
	for _, kid := range left {
		kid.gone(kid.lastLife())
	}
	for _, kid := range static {
		a.startKid(p, kid)
	}
	p.isReady()
	var recent []time.Time
	for {
		p.Check()
		p.eventsMu.Lock()
		events := p.events
		p.events = nil
		p.eventsMu.Unlock()
		if len(events) == 0 {
			p.park(time.Time{}, idle)
		}
		for _, l := range events {
			p.Check()
			if !l.decided {
				l.decided = true
				a.decide(p, l, &recent)
			}
		}
	}
}

// startKid starts an actor and waits for its first state, so the next one can rely on it.
func (a *Actor) startKid(p *Proc, kid *Actor) {
	l := kid.start(p)
	for !l.ready.Load() && l.fate.Load() < ended {
		p.Check()
		p.park(time.Time{}, "the first state of "+kid.spec.name)
	}
}

// decide says what follows when an actor ends.
func (a *Actor) decide(p *Proc, l *Proc, recent *[]time.Time) {
	kid := l.actor
	if !kid.restart.again(l) {
		if l.failed {
			a.sys.say(l, "Stopped")
		}
		a.letGo(kid)
		kid.gone(l)
		l.announce()
		return
	}
	name, sup := a.spec.name, a.spec.sup
	now := time.Now()
	*recent = slices.DeleteFunc(*recent, func(t time.Time) bool {
		return now.Sub(t) >= time.Duration(sup.limit.Per)*time.Millisecond
	})
	if len(*recent) >= sup.limit.Count {
		a.sys.say(l, name+" gives up")
		p.over = append(p.over, l)
		Panic("its actors ended more than %d times in %d ms", sup.limit.Count, sup.limit.Per)
	}
	*recent = append(*recent, now)

	again := []*Actor{kid}
	var over []*Proc
	if sup.strategy != One {
		again = nil
		kids := a.children()
		from := 0
		if sup.strategy == Rest {
			from = slices.Index(kids, kid)
		}
		for _, k := range slices.Backward(kids[from:]) {
			if k == kid {
				again = append(again, k)
				continue
			}
			other := k.lastLife()
			// One that ended by itself just now, and is not worth a restart, has its own turn.
			if other.decided || other.fate.Load() == ended && !k.restart.again(other) {
				continue
			}
			a.stop(p, other)
			over = append(over, other)
			if k.restart == Never {
				a.letGo(k)
				k.gone(other)
			} else {
				again = append(again, k)
			}
		}
		slices.Reverse(again)
	}
	names := make([]string, len(again))
	for i, k := range again {
		names[i] = k.spec.name
	}
	who := strings.Join(names, ", ")
	if len(again) == 1 {
		who = "it"
	}
	a.sys.say(l, fmt.Sprintf("%s restarted %s", name, who))
	// If this supervisor is told to end meanwhile, the news goes out with its own.
	p.over = append(append(p.over, over...), l)
	for _, k := range again {
		a.startKid(p, k)
	}
	news := p.over
	p.over = nil
	for _, o := range news {
		o.announce()
	}
}

// stop ends a life and waits for it, but not forever: Go cannot stop code that never looks.
func (a *Actor) stop(p *Proc, l *Proc) {
	l.decided = true
	l.tellToEnd(Shutdown, false)
	until := time.Now().Add(a.sys.opts.Grace)
	if l.actor.spec.sup != nil {
		until = time.Time{} // it has actors of its own to wait for
	}
	for l.fate.Load() < ended {
		if p.order.Load() == endAtAll {
			return
		}
		if over(until) && l.fate.CompareAndSwap(living, leftBehind) {
			l.reason, l.failed = Shutdown, false
			l.abandon()
			l.actor.undecided(l)
			a.sys.say(l, fmt.Sprintf("It did not end within %d ms and is left behind", a.sys.opts.Grace.Milliseconds()))
			return
		}
		p.park(until, "the end of "+l.actor.spec.name)
	}
}

// stopAll ends the children in reverse, as they may rely on earlier ones.
func (a *Actor) stopAll(p *Proc) {
	a.mu.Lock()
	a.open = false
	a.mu.Unlock()
	for _, kid := range slices.Backward(a.children()) {
		if l := kid.lastLife(); l != nil && l.boss == p && !l.decided {
			a.stop(p, l)
			p.over = append(p.over, l)
		}
	}
}

func (a *Actor) children() []*Actor {
	a.mu.Lock()
	defer a.mu.Unlock()
	return slices.Clone(a.kids)
}

func (a *Actor) lastLife() *Proc {
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.life
}

// letGo forgets an actor that joined later. The others start again with their supervisor.
func (a *Actor) letGo(kid *Actor) {
	if kid.dynamic {
		a.mu.Lock()
		a.kids = slices.DeleteFunc(slices.Clone(a.kids), func(k *Actor) bool { return k == kid })
		a.mu.Unlock()
	}
}
