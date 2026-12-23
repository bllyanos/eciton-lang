package rt

import (
	"fmt"
	"math/rand/v2"
	"sync/atomic"
	"testing"
)

// Many actors send, call, crash, watch and link at random. Every message has to
// be handled at most once, nobody may hang, and the program has to end.
func TestChaos(t *testing.T) {
	for seed := range uint64(12) {
		reg := NewRegistry("chaos")
		var handled atomic.Int64
		const actors, clients, rounds = 12, 40, 150
		_, log, code := play(t, Options{}, func(p *Proc) {
			var groups []Child
			for g := range 4 {
				var children []Child
				for i := range actors / 4 {
					children = append(children, Child{
						Spec: worker("W", nil), As: reg.At(fmt.Sprint(g*actors/4 + i)), Restart: Always})
				}
				groups = append(groups, Child{Spec: Supervisor("Group", Strategy(g%3), Limit{5, 50}, children...)})
			}
			p.SpawnActor(Supervisor("Root", One, Limit{1 << 30, 1}, groups...))
			extra := p.SpawnActor(Supervisor("Extra", One, Limit{1 << 30, 1}))
			// A link can end a client in the middle of any message, also the last
			// one, so that is sent again until it was handled.
			insist := func(a Address, f func(*Proc)) func() {
				var done atomic.Bool
				return func() {
					for !done.Load() {
						p.Send(a, do{func(p *Proc) any { f(p); done.Store(true); return nil }})
						for i := 0; i < 50 && !done.Load(); i++ {
							p.Sleep(1)
						}
					}
				}
			}
			var waits []func()
			for c := range clients {
				rnd := rand.New(rand.NewPCG(seed, uint64(c)))
				client := p.SpawnActor(worker("Client", nil), Under(extra))
				for range rounds / 10 {
					p.Send(client, do{func(p *Proc) any {
						for range 10 {
							to := reg.At(fmt.Sprint(rnd.IntN(actors)))
							switch rnd.IntN(12) {
							case 0:
								p.Send(to, crash{})
							case 1:
								p.Send(to, finish{})
							case 2:
								p.Monitor(to)
							case 3:
								p.Link(to)
							case 4, 5:
								p.Call(to, total{}, CallLimit)
							case 6:
								p.Send(to, busyFor(200))
							default:
								p.Send(to, do{func(*Proc) any { handled.Add(1); return nil }})
							}
						}
						return nil
					}})
				}
				waits = append(waits, insist(client, func(*Proc) {}))
			}
			for _, wait := range waits {
				wait()
			}
			// Everybody who should run does, and answers.
			insist(p.SpawnActor(worker("Client", nil), Under(extra)), func(p *Proc) {
				for i := range actors {
					ask(p, reg.At(fmt.Sprint(i)))
				}
			})()
		})
		if code != 0 {
			t.Fatalf("seed %d: exit %d\n%s", seed, code, log[max(0, len(log)-2000):])
		}
		if handled.Load() == 0 {
			t.Error("nothing was handled")
		}
	}
}

func busyFor(n int) do {
	return do{func(p *Proc) any {
		for range n {
			p.Check()
		}
		return nil
	}}
}
