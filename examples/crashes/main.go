// The sample crashes.swr from the spec, written the way the compiler will write it.
package main

import (
	"strconv"

	"github.com/bllyanos/swarmlang/rt"
)

// registry counters: Counter
var counters = rt.NewRegistry("counters")

type (
	counterState struct{ count int64 }
	counterAdd   struct{ n int64 }
	counterTotal struct{}
)

func counter() *rt.Spec {
	return rt.Server("Counter",
		func(p *rt.Proc) counterState { return counterState{count: 0} },
		func(p *rt.Proc, state counterState, msg any) (counterState, any) {
			next := state
			switch m := msg.(type) {
			case counterAdd:
				if m.n < 0 {
					rt.Panic("negative amount")
				}
				next.count = state.count + m.n
				return next, nil
			case counterTotal:
				return next, state.count
			}
			panic("unreachable")
		})
}

func app() *rt.Spec {
	return rt.Supervisor("App", rt.One, rt.DefaultLimit,
		rt.Child{Spec: counter(), As: counters.At("counter:1")})
}

func main() {
	rt.Main(func(p *rt.Proc) {
		p.SpawnActor(app())
		counter := counters.At("counter:1")
		p.Monitor(counter)
		p.Send(counter, counterAdd{5})
		p.Print("Total " + strconv.FormatInt(p.Call(counter, counterTotal{}, rt.CallLimit).(int64), 10))
		p.Send(counter, counterAdd{-1})
		msg, _ := p.Receive(rt.Infinity)
		if down, ok := msg.(rt.Down); ok {
			p.Print("Down: " + down.Reason)
		}
		p.Print("Total " + strconv.FormatInt(p.Call(counter, counterTotal{}, rt.CallLimit).(int64), 10))
	})
}
