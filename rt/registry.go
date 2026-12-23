package rt

import (
	"cmp"
	"hash/maphash"
	"slices"
	"strconv"
	"sync"
)

// Registry turns names into addresses. Compiled programs keep one in a global
// variable for every `registry` they declare.
type Registry struct{ name string }

// NewRegistry makes a registry. Its name is only for messages.
func NewRegistry(name string) *Registry { return &Registry{name} }

// At is `users("user:1")`. Nobody has to be there.
func (r *Registry) At(name string) Address {
	if name == "" {
		Panic("a name in `%s` cannot be empty", r.name)
	}
	return Address{reg: r, name: name}
}

// Address leads to an actor: to whoever has a name now, or to one that has none.
// Addresses can be compared with ==.
type Address struct {
	reg   *Registry
	name  string
	actor *Actor // only without a registry
}

// Name is the name in the registry, or "" for an actor that has none.
func (a Address) Name() string { return a.name }

func (a Address) String() string {
	switch {
	case a.reg != nil:
		return a.reg.name + "(" + strconv.Quote(a.name) + ")"
	case a.actor != nil:
		return a.actor.spec.name + "#" + strconv.FormatInt(a.actor.id, 10)
	}
	return "nobody"
}

type nameKey struct {
	reg  *Registry
	name string
}

// names says who has which name. It is split, as every message looks here.
type names struct {
	seed   maphash.Seed
	shards [64]struct {
		sync.RWMutex
		held map[nameKey]*Actor
		_    [32]byte
	}
}

func (n *names) init() {
	n.seed = maphash.MakeSeed()
	for i := range n.shards {
		n.shards[i].held = map[nameKey]*Actor{}
	}
}

func (s *System) find(to Address) *Actor {
	if to.reg == nil {
		return to.actor
	}
	shard := &s.names.shards[maphash.String(s.names.seed, to.name)%64]
	shard.RLock()
	defer shard.RUnlock()
	return shard.held[nameKey{to.reg, to.name}]
}

// claim gives an actor its name, or crashes if somebody has it.
func (p *Proc) claim(a *Actor) {
	key := nameKey{a.addr.reg, a.addr.name}
	shard := &p.sys.names.shards[maphash.String(p.sys.names.seed, key.name)%64]
	for {
		shard.Lock()
		holder := shard.held[key]
		var now status
		if holder != nil {
			holder.mu.Lock()
			now = holder.status
			holder.mu.Unlock()
		}
		if holder == nil || now == gone {
			shard.held[key] = a
			shard.Unlock()
			return
		}
		shard.Unlock()
		if now == alive {
			Panic("%s is already registered as %s", holder.spec.name, a.addr)
		}
		p.await(holder, func() bool { return holder.status != undecided })
	}
}

func (n *names) release(a *Actor) {
	if a.addr.reg == nil {
		return
	}
	key := nameKey{a.addr.reg, a.addr.name}
	shard := &n.shards[maphash.String(n.seed, key.name)%64]
	shard.Lock()
	defer shard.Unlock()
	if shard.held[key] == a {
		delete(shard.held, key)
	}
}

// releaseAll takes back the names of actors that never started.
func (s *System) releaseAll(a *Actor) {
	s.names.release(a)
	for _, kid := range a.children() {
		s.releaseAll(kid)
	}
}

// Registered is `registered(users)`: the addresses of all who run, oldest first.
func (p *Proc) Registered(r *Registry) []Address {
	var held []*Actor
	for i := range p.sys.names.shards {
		shard := &p.sys.names.shards[i]
		shard.RLock()
		for key, a := range shard.held {
			if key.reg == r {
				held = append(held, a)
			}
		}
		shard.RUnlock()
	}
	slices.SortFunc(held, func(a, b *Actor) int { return cmp.Compare(a.id, b.id) })
	var found []Address
	for _, a := range held {
		if p.Alive(a.addr) {
			found = append(found, a.addr)
		}
	}
	return found
}
