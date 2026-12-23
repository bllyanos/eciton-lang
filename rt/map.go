package rt

import (
	"iter"
	"math/bits"
	"slices"
)

// Map never changes and keeps the order in which keys were added. Changing one
// entry copies only the path to it in a tree of hashes. The order stands in a
// list of its own, where removed keys stay until they are half of it.
type Map[K, V any] struct {
	root  *branch[K, V]
	order List[*key[K]]
	n     int
}

// key stands for one time a key was added. Adding it again after it was removed
// makes another one, at the end of the order.
type key[K any] struct {
	hash uint64
	k    K
}

// branch has up to 64 places, of which only those in use take memory.
type branch[K, V any] struct {
	used  uint64
	slots []slot[K, V]
}

type slot[K, V any] struct {
	below  *branch[K, V] // or, if nil:
	leaves []leaf[K, V]  // more than one only if their hashes are equal
}

type leaf[K, V any] struct {
	key *key[K]
	v   V
}

// Entry is a key and its value.
type Entry[K, V any] struct {
	Key   K
	Value V
}

// MapOf makes a map. The last value for a key counts.
func MapOf[K, V any](entries ...Entry[K, V]) Map[K, V] {
	var m Map[K, V]
	for _, e := range entries {
		m = m.Put(e.Key, e.Value)
	}
	return m
}

// Len is length(map).
func (m Map[K, V]) Len() int { return m.n }

func (m Map[K, V]) find(hash uint64, k K) *leaf[K, V] {
	b := m.root
	for rest := hash; b != nil; rest >>= 6 {
		bit := uint64(1) << (rest & 63)
		if b.used&bit == 0 {
			return nil
		}
		s := &b.slots[bits.OnesCount64(b.used&(bit-1))]
		if s.below == nil {
			for i := range s.leaves {
				if l := &s.leaves[i]; l.key.hash == hash && Equal(l.key.k, k) {
					return l
				}
			}
			return nil
		}
		b = s.below
	}
	return nil
}

// Get is get(map, k).
func (m Map[K, V]) Get(k K) (V, bool) {
	if m.root != nil {
		if l := m.find(Hash(k), k); l != nil {
			return l.v, true
		}
	}
	var none V
	return none, false
}

// Has is has_key(map, k).
func (m Map[K, V]) Has(k K) bool { _, ok := m.Get(k); return ok }

// At is map[k].
func (m Map[K, V]) At(k K) V {
	v, ok := m.Get(k)
	if !ok {
		Panic("there is no key %#v", k)
	}
	return v
}

// Put is put(map, k, v). A key that is there keeps its place.
func (m Map[K, V]) Put(k K, v V) Map[K, V] {
	hash := Hash(k)
	if old := m.find(hash, k); old != nil {
		m.root = m.root.put(0, leaf[K, V]{old.key, v})
		return m
	}
	added := &key[K]{hash, k}
	m.root = m.root.put(0, leaf[K, V]{added, v})
	m.order = m.order.Append(added)
	m.n++
	return m
}

func (b *branch[K, V]) put(shift uint, l leaf[K, V]) *branch[K, V] {
	bit := uint64(1) << (l.key.hash >> shift & 63)
	if b == nil {
		return &branch[K, V]{bit, []slot[K, V]{{leaves: []leaf[K, V]{l}}}}
	}
	i := bits.OnesCount64(b.used & (bit - 1))
	if b.used&bit == 0 {
		slots := make([]slot[K, V], len(b.slots)+1)
		copy(slots, b.slots[:i])
		slots[i].leaves = []leaf[K, V]{l}
		copy(slots[i+1:], b.slots[i:])
		return &branch[K, V]{b.used | bit, slots}
	}
	slots := slices.Clone(b.slots)
	s := &slots[i]
	switch {
	case s.below != nil:
		s.below = s.below.put(shift+6, l)
	case s.leaves[0].key.hash == l.key.hash:
		s.leaves = slices.Clone(s.leaves)
		if j := slices.IndexFunc(s.leaves, func(o leaf[K, V]) bool { return o.key == l.key }); j >= 0 {
			s.leaves[j] = l
		} else {
			s.leaves = append(s.leaves, l)
		}
	default:
		// Two hashes that were the same so far: they part further down.
		below := hold(shift+6, s.leaves)
		*s = slot[K, V]{below: below.put(shift+6, l)}
	}
	return &branch[K, V]{b.used, slots}
}

func hold[K, V any](shift uint, leaves []leaf[K, V]) *branch[K, V] {
	return &branch[K, V]{1 << (leaves[0].key.hash >> shift & 63), []slot[K, V]{{leaves: leaves}}}
}

// Remove is remove(map, k).
func (m Map[K, V]) Remove(k K) Map[K, V] {
	hash := Hash(k)
	old := m.find(hash, k)
	if old == nil {
		return m
	}
	m.root = m.root.remove(0, old.key)
	m.n--
	if m.order.Len() > 2*m.n+8 {
		keys := make([]*key[K], 0, m.n)
		for l := range m.leaves() {
			keys = append(keys, l.key)
		}
		m.order = ListOf(keys...)
	}
	return m
}

func (b *branch[K, V]) remove(shift uint, k *key[K]) *branch[K, V] {
	bit := uint64(1) << (k.hash >> shift & 63)
	i := bits.OnesCount64(b.used & (bit - 1))
	s := b.slots[i]
	if s.below != nil {
		s.below = s.below.remove(shift+6, k)
	} else {
		s.leaves = slices.DeleteFunc(slices.Clone(s.leaves), func(l leaf[K, V]) bool { return l.key == k })
	}
	if s.below == nil && len(s.leaves) == 0 {
		if len(b.slots) == 1 {
			return nil
		}
		return &branch[K, V]{b.used &^ bit, slices.Delete(slices.Clone(b.slots), i, i+1)}
	}
	slots := slices.Clone(b.slots)
	slots[i] = s
	return &branch[K, V]{b.used, slots}
}

// leaves walks over the entries in order.
func (m Map[K, V]) leaves() iter.Seq[*leaf[K, V]] {
	return func(yield func(*leaf[K, V]) bool) {
		for _, k := range m.order.Slice() {
			// A key that was removed is not found, or another one stands for it now.
			if l := m.find(k.hash, k.k); l != nil && l.key == k && !yield(l) {
				return
			}
		}
	}
}

// All walks over keys and values in the order the keys were added.
func (m Map[K, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for l := range m.leaves() {
			if !yield(l.key.k, l.v) {
				return
			}
		}
	}
}

// Keys is keys(map).
func (m Map[K, V]) Keys() List[K] {
	keys := make([]K, 0, m.n)
	for k := range m.All() {
		keys = append(keys, k)
	}
	return ListOf(keys...)
}

// Values is values(map).
func (m Map[K, V]) Values() List[V] {
	values := make([]V, 0, m.n)
	for _, v := range m.All() {
		values = append(values, v)
	}
	return ListOf(values...)
}

// Equal does not look at the order.
func (m Map[K, V]) Equal(other any) bool {
	o, ok := other.(Map[K, V])
	if !ok || m.n != o.n {
		return false
	}
	for l := range m.leaves() {
		if v := o.find(l.key.hash, l.key.k); v == nil || !Equal(l.v, v.v) {
			return false
		}
	}
	return true
}

// Hash does not look at the order either.
func (m Map[K, V]) Hash() uint64 {
	h := uint64(m.n)
	for l := range m.leaves() {
		h += Mix(l.key.hash, Hash(l.v))
	}
	return h
}
