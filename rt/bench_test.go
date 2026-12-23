package rt

import (
	"io"
	"testing"
)

func bench(b *testing.B, f func(*Proc)) {
	b.ReportAllocs()
	if code := Run(f, Options{Out: io.Discard}); code != 0 {
		b.Fatal(code)
	}
}

func BenchmarkSend(b *testing.B) {
	bench(b, func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		for b.Loop() {
			p.Send(a, add{1})
		}
	})
}

func BenchmarkCall(b *testing.B) {
	at := NewRegistry("r").At("a")
	bench(b, func(p *Proc) {
		p.SpawnActor(worker("W", nil), As(at))
		for b.Loop() {
			ask(p, at)
		}
	})
}

func BenchmarkSpawn(b *testing.B) {
	bench(b, func(p *Proc) {
		for b.Loop() {
			p.SpawnActor(worker("W", nil))
		}
	})
}

func fib(p *Proc, n int) int {
	p.Enter()
	if n > 1 {
		n = fib(p, n-1) + fib(p, n-2)
	}
	p.Leave()
	return n
}

func plainFib(n int) int {
	if n > 1 {
		n = plainFib(n-1) + plainFib(n-2)
	}
	return n
}

func BenchmarkFib30(b *testing.B) {
	bench(b, func(p *Proc) {
		for b.Loop() {
			fib(p, 30)
		}
	})
}

func BenchmarkFib30WithoutChecks(b *testing.B) {
	for b.Loop() {
		plainFib(30)
	}
}

func BenchmarkAppend(b *testing.B) {
	var l List[int]
	for b.Loop() {
		l = l.Append(1)
	}
}

func BenchmarkPut(b *testing.B) {
	var m Map[int, int]
	i := 0
	for b.Loop() {
		m = m.Put(i%100_000, i)
		i++
	}
}
