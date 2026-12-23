package rt

import "hash/maphash"

// Value is what the compiler writes for every type with fields: == compares
// contents, and any value can be a key.
type Value interface {
	Equal(other any) bool
	Hash() uint64
}

// Equal is == in swarm.
func Equal(a, b any) bool {
	if v, ok := a.(Value); ok {
		return v.Equal(b)
	}
	return a == b
}

var seed = maphash.MakeSeed()

// Hash is the same for equal values.
func Hash(v any) uint64 {
	if v, ok := v.(Value); ok {
		return v.Hash()
	}
	return maphash.Comparable(seed, v)
}

// Mix puts the hash of one more part into that of the parts before it.
func Mix(h, part uint64) uint64 {
	h = (h ^ part) * 0x9E3779B97F4A7C15
	return h ^ h>>32
}
