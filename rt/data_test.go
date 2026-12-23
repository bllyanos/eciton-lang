package rt

import (
	"math/rand/v2"
	"slices"
	"testing"
)

// Every list and map is compared with a plain copy, long after others were made from it.
func TestListsNeverChange(t *testing.T) {
	rnd := rand.New(rand.NewPCG(1, 2))
	lists, copies := []List[int]{{}}, [][]int{nil}
	for n := range 20000 {
		i := rnd.IntN(len(lists))
		if rnd.IntN(3) > 0 {
			i = len(lists) - 1
		}
		l, c := lists[i], slices.Clone(copies[i])
		switch rnd.IntN(5) {
		case 0, 1:
			l, c = l.Append(n), append(c, n)
		case 2:
			l, c = l.Prepend(n), append([]int{n}, c...)
		case 3:
			k := min(rnd.IntN(3), len(c))
			l, c = l.Rest(k), c[k:]
		case 4:
			if j := rnd.IntN(len(lists)); len(c)+len(copies[j]) < 200 {
				l, c = l.Concat(lists[j]), append(c, copies[j]...)
			}
		}
		lists, copies = append(lists, l), append(copies, c)
	}
	for i, l := range lists {
		if !slices.Equal(l.Slice(), copies[i]) || !l.Equal(ListOf(slices.Clone(copies[i])...)) {
			t.Fatalf("list %d is %v, not %v", i, l.Slice(), copies[i])
		}
	}
}

type badKey int

func (a badKey) Equal(b any) bool { return a == b }
func (a badKey) Hash() uint64     { return uint64(a % 3) } // so that hashes collide

func testMaps[K comparable](t *testing.T, key func(int) K) {
	type plain struct {
		keys   []K
		values map[K]int
	}
	rnd := rand.New(rand.NewPCG(3, 4))
	maps, copies := []Map[K, int]{{}}, []plain{{values: map[K]int{}}}
	for n := range 6000 {
		i := len(maps) - 1
		if rnd.IntN(10) == 0 {
			i = rnd.IntN(len(maps))
		}
		m, c := maps[i], plain{slices.Clone(copies[i].keys), map[K]int{}}
		for k, v := range copies[i].values {
			c.values[k] = v
		}
		k := key(rnd.IntN(60))
		if rnd.IntN(5) < 3 {
			if _, ok := c.values[k]; !ok {
				c.keys = append(c.keys, k)
			}
			m, c.values[k] = m.Put(k, n), n
		} else {
			m = m.Remove(k)
			delete(c.values, k)
			c.keys = slices.DeleteFunc(c.keys, func(o K) bool { return o == k })
		}
		maps, copies = append(maps, m), append(copies, c)
	}
	for i, m := range maps {
		c := copies[i]
		if !slices.Equal(m.Keys().Slice(), c.keys) || m.Len() != len(c.keys) {
			t.Fatalf("map %d has %v, not %v", i, m.Keys().Slice(), c.keys)
		}
		var other Map[K, int]
		for _, k := range slices.Backward(c.keys) {
			if m.At(k) != c.values[k] {
				t.Fatalf("map %d: wrong value at %v", i, k)
			}
			other = other.Put(k, c.values[k])
		}
		if !m.Equal(other) || m.Hash() != other.Hash() {
			t.Fatalf("map %d differs from the same entries in another order", i)
		}
	}
}

func TestMapsNeverChange(t *testing.T) {
	testMaps(t, func(i int) int { return i })
	testMaps(t, func(i int) badKey { return badKey(i) })
}

func TestAnyValueCanBeAKey(t *testing.T) {
	m := MapOf(Entry[List[string], int]{ListOf("a", "b"), 1})
	if v, ok := m.Get(ListOf("a").Append("b")); !ok || v != 1 {
		t.Fatal("a list with the same items is another key")
	}
	if !Equal(ListOf(m), ListOf(m.Put(ListOf("a", "b"), 1))) {
		t.Fatal("equal maps in lists differ")
	}
}
