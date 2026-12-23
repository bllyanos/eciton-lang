package rt

import (
	"iter"
	"sync/atomic"
)

// List never changes. Lists share their memory: a list made with Append or
// Prepend uses the free room next to the old one if nobody took it yet, so
// building a list item by item takes no more copies than a Go slice does.
type List[T any] struct {
	room   *room[T]
	lo, hi int
}

// room is a stretch of memory. Items between lo and hi are taken and never
// written again. Whoever moves a border owns the place behind it.
type room[T any] struct {
	items  []T
	lo, hi atomic.Int64
}

// ListOf makes a list. The slice belongs to the list from then on.
func ListOf[T any](items ...T) List[T] {
	if len(items) == 0 {
		return List[T]{}
	}
	r := &room[T]{items: items[:len(items):len(items)]}
	r.hi.Store(int64(len(items)))
	return List[T]{r, 0, len(items)}
}

// Len is length(list).
func (l List[T]) Len() int { return l.hi - l.lo }

// At is list[i].
func (l List[T]) At(i int64) T {
	if i < 0 || i >= int64(l.Len()) {
		Panic("index %d is out of range (length %d)", i, l.Len())
	}
	return l.room.items[l.lo+int(i)]
}

// Slice is for reading only.
func (l List[T]) Slice() []T {
	if l.room == nil {
		return nil
	}
	return l.room.items[l.lo:l.hi:l.hi]
}

// All walks over positions and items.
func (l List[T]) All() iter.Seq2[int64, T] {
	return func(yield func(int64, T) bool) {
		for i, v := range l.Slice() {
			if !yield(int64(i), v) {
				return
			}
		}
	}
}

// grow copies the list to where there is room before or after it.
func (l List[T]) grow(before, after int) List[T] {
	n := l.Len()
	r := &room[T]{items: make([]T, before+n+after)}
	copy(r.items[before:], l.Slice())
	r.lo.Store(int64(before))
	r.hi.Store(int64(before + n))
	return List[T]{r, before, before + n}
}

// Append is append(list, v).
func (l List[T]) Append(v T) List[T] {
	if l.room == nil || l.hi == len(l.room.items) || !l.room.hi.CompareAndSwap(int64(l.hi), int64(l.hi+1)) {
		l = l.grow(0, max(4, l.Len()))
		l.room.hi.Add(1)
	}
	l.room.items[l.hi] = v
	l.hi++
	return l
}

// Prepend is [v | list].
func (l List[T]) Prepend(v T) List[T] {
	if l.room == nil || l.lo == 0 || !l.room.lo.CompareAndSwap(int64(l.lo), int64(l.lo-1)) {
		l = l.grow(max(4, l.Len()), 0)
		l.room.lo.Add(-1)
	}
	l.lo--
	l.room.items[l.lo] = v
	return l
}

// Concat is a + b.
func (l List[T]) Concat(m List[T]) List[T] {
	n := m.Len()
	switch {
	case n == 0:
		return l
	case l.Len() == 0:
		return m
	}
	if l.hi+n > len(l.room.items) || !l.room.hi.CompareAndSwap(int64(l.hi), int64(l.hi+n)) {
		l = l.grow(0, max(n, l.Len()))
		l.room.hi.Add(int64(n))
	}
	copy(l.room.items[l.hi:], m.Slice())
	l.hi += n
	return l
}

// Rest is the list without its first n items, for patterns like [first | rest].
func (l List[T]) Rest(n int) List[T] {
	if n >= l.Len() {
		return List[T]{}
	}
	l.lo += n
	return l
}

// Equal compares the items in order.
func (l List[T]) Equal(other any) bool {
	m, ok := other.(List[T])
	if !ok || l.Len() != m.Len() {
		return false
	}
	b := m.Slice()
	for i, v := range l.Slice() {
		if !Equal(v, b[i]) {
			return false
		}
	}
	return true
}

// Hash makes a list usable as a key.
func (l List[T]) Hash() uint64 {
	h := uint64(l.Len())
	for _, v := range l.Slice() {
		h = Mix(h, Hash(v))
	}
	return h
}
