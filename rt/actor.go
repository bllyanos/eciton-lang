package rt

import (
	"fmt"
	"sync"
	"sync/atomic"
	"time"
)

type kind uint8

const (
	kindActor kind = iota
	kindMain
	kindTask // a function that was spawned
)

// Spec says what an actor is and does. [Server] and [Supervisor] make one, with
// its arguments already filled in.
type Spec struct {
	name string
	kind kind
	run  func(*Proc)
	sup  *supSpec // only for supervisors
}

// Server describes a server. init makes the first state, again after every
// restart. handle takes one message and returns the next state and the reply. If
// it crashes, the state it would have returned never existed.
func Server[S any](name string, init func(*Proc) S, handle func(p *Proc, state S, msg any) (S, any)) *Spec {
	return &Spec{name: name, run: func(p *Proc) {
		state := init(p)
		p.isReady()
		for {
			m, _ := p.take(time.Time{}, idle)
			p.serving.Store(m.reply)
			var answer any
			state, answer = handle(p, state, m.value)
			if m.reply != nil {
				p.serving.Store(nil)
				m.reply.answer(answer)
			}
		}
	}}
}

type status uint8

const (
	alive     status = iota
	undecided        // its life is over, and its supervisor has not said what follows
	gone
)

// Actor is what stays the same through every life: its name, its mailbox and its supervisor.
type Actor struct {
	sys  *System
	id   int64
	spec *Spec
	addr Address

	// Never change once it started.
	parent  *Actor
	restart Restart
	dynamic bool // joined its supervisor later, with `under`

	mu       sync.Mutex
	status   status
	life     *Proc
	box      box
	receiver *Proc   // waits for a message
	senders  []*Proc // wait for room
	deciders []*Proc // wait until it is no longer undecided

	// Only for supervisors.
	kids []*Actor
	open bool // takes new actors
}

func (s *System) newActor(spec *Spec) *Actor {
	a := &Actor{sys: s, id: s.actors.Add(1), spec: spec}
	a.addr = Address{actor: a}
	return a
}

// start begins a life. What waits in the mailbox stays there.
func (a *Actor) start(boss *Proc) *Proc {
	p := &Proc{sys: a.sys, actor: a, boss: boss, wake: make(chan struct{}, 1)}
	p.limit.Store(int64(a.sys.opts.MaxDepth))
	a.sys.add(p)
	a.mu.Lock()
	a.life, a.status, a.receiver, a.open = p, alive, nil, a.spec.sup != nil
	waiting := a.deciders
	a.deciders = nil
	a.mu.Unlock()
	for _, w := range waiting {
		w.unpark()
	}
	go p.live()
	return p
}

func (a *Actor) undecided(p *Proc) {
	a.mu.Lock()
	defer a.mu.Unlock()
	if a.life == p {
		a.status, a.open = undecided, false
	}
}

// gone means that no life follows. Nobody waits for this actor any longer.
func (a *Actor) gone(last *Proc) {
	a.mu.Lock()
	a.status, a.open = gone, false
	waiting := append(a.senders, a.deciders...)
	for _, p := range a.senders {
		p.queued = false
	}
	a.senders, a.deciders = nil, nil
	left := a.box
	a.box = box{}
	kids := a.kids
	a.mu.Unlock()
	for left.n > 0 {
		if m := left.pop(); m.reply != nil {
			m.reply.fail(last)
		}
	}
	for _, p := range waiting {
		p.unpark()
	}
	if !a.mayReturn() {
		a.sys.names.release(a)
	}
	for _, kid := range kids {
		kid.mu.Lock()
		life := kid.life
		kid.mu.Unlock()
		if life == nil {
			life = last
		}
		kid.gone(life)
	}
}

// mayReturn is true for actors that start again whenever their supervisor does.
func (a *Actor) mayReturn() bool {
	for ; a.parent != nil && !a.dynamic; a = a.parent {
		a.parent.mu.Lock()
		over := a.parent.status == gone
		a.parent.mu.Unlock()
		if !over {
			return true
		}
	}
	return false
}

// ---- mailbox

type message struct {
	value any
	reply *reply // nil unless somebody waits for an answer
}

// box is a queue in a ring that grows when it has to. News about other actors
// may go over the limit that senders have.
type box struct {
	ring []message
	head int
	n    int
}

func (b *box) push(m message) {
	if b.n == len(b.ring) {
		ring := make([]message, max(4, 2*b.n))
		for i := range b.n {
			ring[i] = b.ring[(b.head+i)%len(b.ring)]
		}
		b.ring, b.head = ring, 0
	}
	b.ring[(b.head+b.n)%len(b.ring)] = m
	b.n++
}

func (b *box) pop() message {
	m := b.ring[b.head]
	b.ring[b.head] = message{}
	b.head = (b.head + 1) % len(b.ring)
	b.n--
	return m
}

// nextSender takes the first waiting sender out of the queue if there is room.
func (a *Actor) nextSender() *Proc {
	if len(a.senders) == 0 || a.box.n >= MailboxSize {
		return nil
	}
	p := a.senders[0]
	a.senders[0] = nil
	a.senders = a.senders[1:]
	p.queued = false
	return p
}

// giveUp is for a sender that no longer wants to wait. If it was just told that
// there is room, somebody else can have it.
func (a *Actor) giveUp(p *Proc) {
	a.mu.Lock()
	if p.queued {
		for i, other := range a.senders {
			if other == p {
				a.senders = append(a.senders[:i:i], a.senders[i+1:]...)
				break
			}
		}
		p.queued = false
	}
	next := a.nextSender()
	a.mu.Unlock()
	if next != nil {
		next.unpark()
	}
}

type delivery uint8

const (
	delivered delivery = iota
	nobody
	tooLate
)

// deliver puts a message in the mailbox behind an address and waits while it is full.
func (p *Proc) deliver(to Address, m message, until time.Time) delivery {
	var waitedAt *Actor
	for {
		if waitedAt != nil && (p.mustEnd() || over(until)) {
			waitedAt.giveUp(p)
			p.Check()
			return tooLate
		}
		p.Check()
		// Looked up again every time: the name may belong to somebody else by now.
		a := p.sys.find(to)
		if waitedAt != nil && a != waitedAt {
			waitedAt.giveUp(p)
			waitedAt = nil
		}
		if a == nil {
			return nobody
		}
		if a.spec.sup != nil {
			Panic("%s is a supervisor and takes no messages. Send them to its children", a.spec.name)
		}
		a.mu.Lock()
		if a.status == gone {
			a.mu.Unlock()
			return nobody
		}
		if a.box.n < MailboxSize && !p.queued {
			a.box.push(m)
			r := a.receiver
			a.receiver = nil
			a.mu.Unlock()
			if r != nil {
				r.unpark()
			}
			return delivered
		}
		if !p.queued {
			a.senders = append(a.senders, p)
			p.queued = true
		}
		a.mu.Unlock()
		waitedAt = a
		p.park(until, "room in the mailbox of "+a.spec.name)
	}
}

// news arrives also in a full mailbox, but only in the life that asked for it.
func (p *Proc) news(d Down) {
	a := p.actor
	a.mu.Lock()
	var r *Proc
	if a.life == p && a.status == alive {
		a.box.push(message{value: d})
		r, a.receiver = a.receiver, nil
	}
	a.mu.Unlock()
	if r != nil {
		r.unpark()
	}
}

func (p *Proc) take(until time.Time, what string) (message, bool) {
	a := p.actor
	for {
		p.Check()
		a.mu.Lock()
		if a.life == p && a.box.n > 0 {
			m := a.box.pop()
			next := a.nextSender()
			a.mu.Unlock()
			if next != nil {
				next.unpark()
			}
			return m, true
		}
		if a.life == p {
			a.receiver = p
		}
		a.mu.Unlock()
		if over(until) {
			return message{}, false
		}
		p.park(until, what)
	}
}

// ---- messages

// Send is `to ! msg`. It waits while the mailbox is full. A message to an actor
// that is gone disappears.
func (p *Proc) Send(to Address, msg any) { p.deliver(to, message{value: msg}, time.Time{}) }

// SendAfter is `to ! msg after ms`.
func (p *Proc) SendAfter(to Address, msg any, ms Millis) {
	if ms.until().IsZero() {
		return
	}
	p.Spawn("a delayed message", func(p *Proc) {
		p.Sleep(ms)
		p.Send(to, msg)
	})
}

// Receive waits for the next message. It is false if none came in time.
func (p *Proc) Receive(ms Millis) (any, bool) {
	m, ok := p.take(ms.until(), "a message")
	return m.value, ok
}

const (
	open = iota
	answered
	failed
	forgotten
)

// reply is where the answer to one call goes. Whoever changes its state first wins.
type reply struct {
	state  atomic.Int32
	caller *Proc
	value  any
	why    string
}

func (r *reply) answer(v any) {
	r.value = v
	if r.state.CompareAndSwap(open, answered) {
		r.caller.unpark()
	}
}

func (r *reply) fail(l *Proc) {
	r.why = l.actor.spec.name + " "
	switch {
	case l.failed:
		r.why += "crashed while answering: " + l.reason
	case l.reason == Shutdown:
		r.why += "was shut down before it answered"
	default:
		r.why += "stopped before it answered"
	}
	if r.state.CompareAndSwap(open, failed) {
		r.caller.unpark()
	}
}

// Call is `to !? msg within ms`. If no answer comes, the caller crashes.
func (p *Proc) Call(to Address, msg any, limit Millis) any {
	a := p.sys.find(to)
	if a == nil {
		Panic("nobody is registered as %s", to)
	}
	if a == p.actor {
		Panic("an actor that waits for its own reply would wait forever")
	}
	r := &reply{caller: p}
	until := limit.until()
	switch p.deliver(to, message{msg, r}, until) {
	case nobody:
		Panic("%s has stopped", a.spec.name)
	case tooLate:
		Panic("%s did not answer within %d ms", a.spec.name, limit)
	}
	for {
		switch r.state.Load() {
		case answered:
			return r.value
		case failed:
			Panic("%s", r.why)
		}
		if p.mustEnd() || over(until) {
			if r.state.CompareAndSwap(open, forgotten) {
				p.Check()
				Panic("%s did not answer within %d ms", a.spec.name, limit)
			}
			continue
		}
		p.park(until, "an answer from "+a.spec.name)
	}
}

// ---- starting, watching

// Spawn runs a function on its own. If it crashes, the program ends, as nobody
// is there to decide something else.
func (p *Proc) Spawn(name string, f func(*Proc)) {
	p.sys.newActor(&Spec{name: name, kind: kindTask, run: f}).start(nil)
}

// SpawnOption is `as` or `under`.
type SpawnOption func(*Actor, *Address)

// As files the actor in a registry.
func As(addr Address) SpawnOption { return func(a *Actor, _ *Address) { a.addr = addr } }

// Under hands the actor to a supervisor that already runs.
func Under(sup Address) SpawnOption { return func(_ *Actor, s *Address) { *s = sup } }

// SpawnActor starts a server or a supervisor and returns its address.
func (p *Proc) SpawnActor(spec *Spec, opts ...SpawnOption) Address {
	p.Check()
	a := p.sys.newActor(spec)
	var under Address
	for _, opt := range opts {
		opt(a, &under)
	}
	var sup *Actor
	if under != (Address{}) {
		if sup = p.sys.find(under); sup == nil {
			Panic("nobody is registered as %s", under)
		}
		if sup.spec.sup == nil {
			Panic("%s is not a supervisor", sup.spec.name)
		}
		a.parent, a.restart, a.dynamic = sup, OnCrash, true
	}
	p.prepare(a)
	if sup == nil {
		a.start(nil)
	} else if !p.join(sup, a) {
		p.sys.releaseAll(a)
		Panic("%s has stopped, so it cannot take new actors", sup.spec.name)
	}
	return a.addr
}

// prepare files an actor and, for a supervisor, everything it will start.
func (p *Proc) prepare(a *Actor) {
	done := false
	defer func() {
		if !done {
			p.sys.releaseAll(a)
		}
	}()
	if a.addr.reg != nil {
		p.claim(a)
	}
	if a.spec.sup != nil {
		for _, c := range a.spec.sup.children {
			kid := p.sys.newActor(c.Spec)
			kid.parent, kid.restart = a, c.Restart
			if c.As != (Address{}) {
				kid.addr = c.As
			}
			a.kids = append(a.kids, kid)
			p.prepare(kid)
		}
	}
	done = true
}

// await waits until something settles about an actor. settled runs with its lock held.
func (p *Proc) await(a *Actor, settled func() bool) {
	for {
		p.Check()
		a.mu.Lock()
		ok := settled()
		if !ok {
			a.deciders = append(a.deciders, p)
		}
		a.mu.Unlock()
		if ok {
			return
		}
		p.park(time.Time{}, "a decision about "+a.spec.name)
	}
}

// join starts an actor under a supervisor. It is false if that one is gone.
func (p *Proc) join(sup, a *Actor) bool {
	joined := false
	p.await(sup, func() bool {
		if sup.open {
			sup.kids = append(sup.kids, a)
			a.start(sup.life)
			joined = true
		}
		return joined || sup.status == gone
	})
	return joined
}

// Self is the address of the running actor.
func (p *Proc) Self() Address { return p.actor.addr }

// Alive says whether an actor still runs.
func (p *Proc) Alive(addr Address) bool {
	a := p.sys.find(addr)
	if a == nil {
		return false
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.status != gone
}

// Down is what a monitor hears.
type Down struct {
	Who    Address
	Reason string // [Normal], [Shutdown], or the message of the crash
}

type watch struct {
	watcher, target *Proc
	who             Address
}

// watched finds the life to watch, and locks System.lives. An actor that its
// supervisor has yet to start is waited for.
func (p *Proc) watched(who Address, word string) *Proc {
	a := p.sys.find(who)
	if a == nil {
		Panic("nobody is registered as %s", who)
	}
	if a == p.actor {
		Panic("`%s` needs another actor, not the one that runs it", word)
	}
	p.await(a, func() bool { return a.life != nil || a.status == gone })
	p.sys.lives.Lock()
	return a.lastLife()
}

// Monitor sends a [Down] to this actor when the other one ends, or right away if it has.
func (p *Proc) Monitor(who Address) {
	l := p.watched(who, "monitor")
	defer p.sys.lives.Unlock()
	switch {
	case l == nil: // its supervisor ended before it could start it
		p.news(Down{who, Shutdown})
		return
	case l.announced:
		p.news(Down{who, l.reason})
		return
	}
	w := &watch{p, l, who}
	put(&l.watchers, w)
	put(&p.watching, w)
}

// Link makes two actors end together, unless one simply finishes.
func (p *Proc) Link(who Address) {
	l := p.watched(who, "link")
	defer p.sys.lives.Unlock()
	if l == nil || l.announced {
		Panic("cannot link to %s: it has already ended", who)
	}
	put(&l.links, p)
	put(&p.links, l)
}

func put[K comparable](set *map[K]struct{}, k K) {
	if *set == nil {
		*set = map[K]struct{}{}
	}
	(*set)[k] = struct{}{}
}

// announce tells everybody that a life is over. That happens once it is clear
// what follows, so whoever hears it can already reach the next life.
func (p *Proc) announce() {
	for _, l := range p.over {
		l.announce()
	}
	p.over = nil
	s := p.sys
	s.lives.Lock()
	if p.announced {
		s.lives.Unlock()
		return
	}
	p.announced = true
	watchers, links := p.watchers, p.links
	for w := range p.watching {
		delete(w.target.watchers, w)
	}
	for w := range watchers {
		delete(w.watcher.watching, w)
	}
	for l := range links {
		delete(l.links, p)
	}
	p.watchers, p.watching, p.links = nil, nil, nil
	s.lives.Unlock()

	if r := p.serving.Load(); r != nil {
		r.fail(p)
	}
	for w := range watchers {
		w.watcher.news(Down{w.who, p.reason})
	}
	if p.reason == Normal && !p.failed {
		return
	}
	why := "crashed: " + p.reason
	if !p.failed {
		why = "was shut down"
	}
	for l := range links {
		l.tellToEnd(fmt.Sprintf("its link %s %s", p.actor.spec.name, why), true)
	}
}
