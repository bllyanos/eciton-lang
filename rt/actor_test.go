package rt

import (
	"bytes"
	"fmt"
	"runtime"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

// play runs a program and returns what it printed, what it logged and its exit code.
func play(t *testing.T, opts Options, main func(*Proc)) (string, string, int) {
	t.Helper()
	var out, log bytes.Buffer
	opts.Out, opts.Log = &out, &log
	done := make(chan int, 1)
	go func() { done <- Run(main, opts) }()
	select {
	case code := <-done:
		return out.String(), log.String(), code
	case <-time.After(20 * time.Second):
		buf := make([]byte, 1<<16)
		t.Fatalf("the program hangs\n%s", buf[:runtime.Stack(buf, true)])
		return "", "", 0
	}
}

func prints(t *testing.T, want string, main func(*Proc)) string {
	t.Helper()
	out, log, code := play(t, Options{}, main)
	if got := strings.TrimSpace(out); got != want || code != 0 {
		t.Fatalf("exit %d\nprinted: %q\nwanted:  %q\nlog: %s", code, got, want, log)
	}
	return log
}

func fails(t *testing.T, want string, main func(*Proc)) string {
	t.Helper()
	out, log, code := play(t, Options{}, main)
	if code != 1 || !strings.Contains(log, want) {
		t.Fatalf("exit %d, wanted 1 and %q\nlog: %s", code, want, log)
	}
	return out
}

func wantLog(t *testing.T, log, want string) {
	t.Helper()
	if !strings.Contains(log, want) {
		t.Fatalf("log: %s\nwanted: %s", log, want)
	}
}

type (
	add    struct{ n int }
	total  struct{}
	crash  struct{}
	finish struct{}
	busy   struct{}
	nap    struct{ ms Millis }
	do     struct{ f func(*Proc) any } // does anything inside the actor
)

// worker counts and does whatever a test needs. begin runs for every first state.
func worker(name string, begin func(*Proc)) *Spec {
	return Server(name, func(p *Proc) int {
		if begin != nil {
			begin(p)
		}
		return 0
	}, func(p *Proc, n int, msg any) (int, any) {
		p.Enter()
		defer p.Leave()
		switch m := msg.(type) {
		case add:
			return n + m.n, nil
		case total:
			return n, n
		case crash:
			Panic("boom")
		case finish:
			p.Stop()
		case busy:
			for {
				p.Check()
			}
		case nap:
			p.Sleep(m.ms)
		case do:
			return n, m.f(p)
		case Down:
			p.Print("heard " + m.Reason)
		}
		return n, nil
	})
}

func ask(p *Proc, a Address) any { return p.Call(a, total{}, CallLimit) }

// until waits for something that another actor does.
func until(p *Proc, ok func() bool) {
	for !ok() {
		p.Sleep(1)
	}
}

func TestServerKeepsState(t *testing.T) {
	prints(t, "500500", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		for i := range 1001 {
			p.Send(a, add{i})
		}
		p.Print(fmt.Sprint(ask(p, a)))
	})
}

func TestCrashedMessageLeavesNoState(t *testing.T) {
	reg := NewRegistry("workers")
	log := prints(t, "5 0", func(p *Proc) {
		p.SpawnActor(Supervisor("App", One, DefaultLimit, Child{Spec: worker("W", nil), As: reg.At("a")}))
		p.Send(reg.At("a"), add{5})
		before := ask(p, reg.At("a"))
		p.Send(reg.At("a"), crash{})
		p.Print(fmt.Sprint(before, ask(p, reg.At("a"))))
	})
	wantLog(t, log, "[W crashed: boom. App restarted it]")
}

func TestWaitingMessagesSurviveARestart(t *testing.T) {
	reg := NewRegistry("workers")
	prints(t, "10", func(p *Proc) {
		p.SpawnActor(Supervisor("App", One, DefaultLimit, Child{Spec: worker("W", nil), As: reg.At("a")}))
		p.Send(reg.At("a"), nap{20})
		p.Send(reg.At("a"), crash{})
		for range 10 {
			p.Send(reg.At("a"), add{1})
		}
		p.Print(fmt.Sprint(ask(p, reg.At("a"))))
	})
}

func TestFullMailboxMakesSendersWait(t *testing.T) {
	prints(t, "true true 40", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		p.Send(a, nap{60})
		until(p, func() bool { a.actor.mu.Lock(); defer a.actor.mu.Unlock(); return a.actor.box.n == 0 })
		begin := time.Now()
		for range MailboxSize {
			p.Send(a, add{1})
		}
		quick := time.Since(begin) < 40*time.Millisecond
		for range 40 - MailboxSize {
			p.Send(a, add{1})
		}
		p.Print(fmt.Sprint(quick, time.Since(begin) > 30*time.Millisecond, ask(p, a)))
	})
}

func TestCalls(t *testing.T) {
	fails(t, "main crashed: W did not answer within 20 ms", func(p *Proc) {
		p.Call(p.SpawnActor(worker("W", nil)), nap{500}, 20)
	})
	fails(t, "main crashed: W crashed while answering: boom", func(p *Proc) {
		p.Call(p.SpawnActor(worker("W", nil)), crash{}, Infinity)
	})
	fails(t, "main crashed: W stopped before it answered", func(p *Proc) {
		p.Call(p.SpawnActor(worker("W", nil)), finish{}, Infinity)
	})
	fails(t, "nobody is registered as users(\"x\")", func(p *Proc) {
		p.Call(NewRegistry("users").At("x"), total{}, CallLimit)
	})
	// One that waits in the mailbox hears about the end too.
	fails(t, "main crashed: W crashed while answering: boom", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		p.Send(a, nap{20})
		p.Send(a, crash{})
		ask(p, a)
	})
	// A late answer does not disturb the next call.
	prints(t, "3", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		b := p.SpawnActor(worker("B", nil))
		p.Send(b, do{func(p *Proc) any { p.Call(a, nap{30}, 10); return nil }})
		p.Sleep(15)
		p.Send(a, add{3})
		p.Print(fmt.Sprint(ask(p, a)))
	})
}

func TestMessageToNobodyDisappears(t *testing.T) {
	prints(t, "false on", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		p.Send(a, finish{})
		until(p, func() bool { return !p.Alive(a) })
		p.Send(a, add{1})
		p.Send(NewRegistry("users").At("x"), add{1})
		p.Print(fmt.Sprint(p.Alive(a), " on"))
	})
}

func TestSendersWaitingAtAnActorThatEndsGoOn(t *testing.T) {
	prints(t, "on", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		p.Send(a, nap{20})
		p.Send(a, finish{})
		for range 50 {
			p.Send(a, add{1})
		}
		p.Print("on")
	})
}

func TestDeadlock(t *testing.T) {
	fails(t, "main waits for an answer from A", func(p *Proc) {
		reg := NewRegistry("r")
		call := func(to string) do {
			return do{func(p *Proc) any { p.Sleep(5); return p.Call(reg.At(to), total{}, Infinity) }}
		}
		p.SpawnActor(worker("A", nil), As(reg.At("a")))
		p.SpawnActor(worker("B", nil), As(reg.At("b")))
		p.Send(reg.At("b"), call("a"))
		p.Call(reg.At("a"), call("b"), Infinity)
	})
	fails(t, "deadlock", func(p *Proc) { p.Receive(Infinity) })
	fails(t, "an actor that waits for its own reply", func(p *Proc) {
		a := p.SpawnActor(worker("A", nil))
		p.Call(a, do{func(p *Proc) any { return ask(p, p.Self()) }}, Infinity)
	})
}

func TestAServiceThatWaitsIsNoDeadlock(t *testing.T) {
	done := make(chan int, 1)
	go func() {
		done <- Run(func(p *Proc) {
			p.SpawnActor(worker("W", nil))
			p.Sleep(Infinity)
		}, Options{Out: &bytes.Buffer{}, Log: &bytes.Buffer{}})
	}()
	select {
	case code := <-done:
		t.Fatalf("ended with %d", code)
	case <-time.After(100 * time.Millisecond):
	}
}

func TestReceiveAndSendAfter(t *testing.T) {
	prints(t, "false hello", func(p *Proc) {
		_, ok := p.Receive(5)
		p.SendAfter(p.Self(), "hello", 5)
		msg, _ := p.Receive(Infinity)
		p.Print(fmt.Sprint(ok, " ", msg))
	})
}

func TestStackOverflowEndsOnlyOneActor(t *testing.T) {
	var deep func(p *Proc, n int) int
	deep = func(p *Proc, n int) int { p.Enter(); r := deep(p, n+1) + 1; p.Leave(); return r }
	log := prints(t, "cleaned\ndown: stack overflow: more than 250000 nested calls", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		p.Monitor(a)
		p.Send(a, do{func(p *Proc) any {
			defer p.Later(func() { p.Enter(); p.Print("cleaned"); p.Leave() })()
			return deep(p, 0)
		}})
		d, _ := p.Receive(Infinity)
		p.Print("down: " + d.(Down).Reason)
	})
	wantLog(t, log, "[W crashed: stack overflow")
}

func TestABusyActorCanBeStopped(t *testing.T) {
	log := prints(t, "closed\nheard: its link B crashed: boom", func(p *Proc) {
		b := p.SpawnActor(worker("B", nil))
		a := p.SpawnActor(worker("A", nil))
		p.Monitor(a)
		p.Send(a, do{func(p *Proc) any {
			p.Link(b)
			defer p.Later(func() { p.Check(); p.Sleep(1); p.Print("closed") })()
			p.Send(b, crash{})
			for {
				p.Check()
			}
		}})
		d, _ := p.Receive(Infinity)
		p.Print("heard: " + d.(Down).Reason)
	})
	wantLog(t, log, "[A crashed: its link B crashed: boom. Stopped]")
}

func TestLinks(t *testing.T) {
	fails(t, "main crashed: its link W crashed: boom", func(p *Proc) {
		a := p.SpawnActor(worker("W", nil))
		p.Link(a)
		p.Send(a, crash{})
		p.Sleep(Infinity)
	})
	prints(t, "true", func(p *Proc) {
		a, b := p.SpawnActor(worker("A", nil)), p.SpawnActor(worker("B", nil))
		p.Call(a, do{func(p *Proc) any { p.Link(b); return nil }}, CallLimit)
		p.Monitor(b)
		p.Send(b, finish{})
		p.Receive(Infinity)
		p.Print(fmt.Sprint(p.Alive(a)))
	})
}

func TestMonitors(t *testing.T) {
	prints(t, "boom true\nnormal\nfalse", func(p *Proc) {
		a, b := p.SpawnActor(worker("A", nil)), p.SpawnActor(worker("B", nil))
		p.Monitor(a)
		p.Send(a, crash{})
		m, _ := p.Receive(Infinity)
		p.Print(fmt.Sprint(m.(Down).Reason, " ", m.(Down).Who == a))
		p.Send(b, finish{})
		until(p, func() bool { return !p.Alive(b) })
		p.Monitor(b) // too late, so it hears at once
		m, _ = p.Receive(Infinity)
		p.Print(m.(Down).Reason)
		_, again := p.Receive(5) // and only once
		p.Print(fmt.Sprint(again))
	})
}

func TestWhoeverHearsOfACrashReachesTheNextLife(t *testing.T) {
	reg := NewRegistry("w")
	for range 200 {
		prints(t, "true 0", func(p *Proc) {
			p.SpawnActor(Supervisor("App", One, DefaultLimit, Child{Spec: worker("W", nil), As: reg.At("a")}))
			p.Monitor(reg.At("a"))
			p.Send(reg.At("a"), add{1})
			p.Send(reg.At("a"), crash{})
			p.Receive(Infinity)
			p.Print(fmt.Sprint(p.Alive(reg.At("a")), ask(p, reg.At("a"))))
		})
	}
}

// ---- supervisors

func family(reg *Registry, strategy Strategy, limit Limit, restart ...Restart) *Spec {
	var children []Child
	for i, name := range []string{"a", "b", "c"} {
		c := Child{Spec: worker(name, func(p *Proc) { p.Print("start " + name) }), As: reg.At(name)}
		if restart != nil {
			c.Restart = restart[i]
		}
		children = append(children, c)
	}
	return Supervisor("App", strategy, limit, children...)
}

func TestStrategies(t *testing.T) {
	const first = "start a\nstart b\nstart c\n"
	for strategy, want := range map[Strategy][2]string{
		One:  {"start b", "restarted it"},
		All:  {"start a\nstart b\nstart c", "restarted a, b, c"},
		Rest: {"start b\nstart c", "restarted b, c"},
	} {
		reg := NewRegistry("w")
		log := prints(t, first+want[0], func(p *Proc) {
			p.SpawnActor(family(reg, strategy, DefaultLimit))
			ask(p, reg.At("c"))
			p.Monitor(reg.At("b"))
			p.Send(reg.At("b"), crash{})
			p.Receive(Infinity)
			for _, name := range []string{"a", "b", "c"} {
				ask(p, reg.At(name))
			}
		})
		wantLog(t, log, "[b crashed: boom. App "+want[1]+"]")
	}
}

func TestWhenAChildIsWorthRestarting(t *testing.T) {
	for msg, want := range map[any]string{crash{}: "true true false", finish{}: "true false false"} {
		reg := NewRegistry("w")
		out, _, _ := play(t, Options{}, func(p *Proc) {
			p.SpawnActor(family(reg, One, DefaultLimit, Always, OnCrash, Never))
			for _, name := range []string{"a", "b", "c"} {
				p.Monitor(reg.At(name))
				p.Send(reg.At(name), msg)
				p.Receive(Infinity)
			}
			p.Print(fmt.Sprint(p.Alive(reg.At("a")), p.Alive(reg.At("b")), p.Alive(reg.At("c"))))
		})
		if !strings.HasSuffix(out, want+"\n") {
			t.Errorf("%T: %s, wanted %s", msg, out, want)
		}
	}
}

func TestSupervisorGivesUp(t *testing.T) {
	reg := NewRegistry("w")
	_, log, _ := play(t, Options{}, func(p *Proc) {
		app := p.SpawnActor(family(reg, One, Limit{2, 1000}))
		p.Monitor(app)
		for range 3 {
			p.Send(reg.At("b"), crash{})
		}
		p.Receive(Infinity)
		if p.Alive(app) || p.Alive(reg.At("a")) || len(p.Registered(reg)) != 0 {
			t.Error("somebody is left")
		}
	})
	wantLog(t, log, "App gives up]\n[App crashed: its actors ended more than 2 times in 1000 ms. Stopped]")
}

func TestASupervisorAboveStartsTheWholeFamilyAgain(t *testing.T) {
	reg := NewRegistry("w")
	log := prints(t, "start a\nstart b\nstart c\nstart b\nstart a\nstart b\nstart c\n0", func(p *Proc) {
		p.SpawnActor(Supervisor("Root", One, DefaultLimit, Child{Spec: family(reg, One, Limit{1, 1000})}))
		ask(p, reg.At("c"))
		p.Send(reg.At("b"), crash{})
		p.Send(reg.At("b"), crash{})
		p.Send(reg.At("b"), add{0})
		ask(p, reg.At("b"))
		ask(p, reg.At("c"))
		p.Print(fmt.Sprint(ask(p, reg.At("a"))))
	})
	wantLog(t, log, "Root restarted it]")
}

func TestActorsThatJoinLater(t *testing.T) {
	reg := NewRegistry("users")
	log := prints(t, "0 [users(\"1\") users(\"2\")]\n[users(\"2\")]", func(p *Proc) {
		p.SpawnActor(Supervisor("Sessions", One, DefaultLimit), As(NewRegistry("s").At("main")))
		sup := p.SpawnActor(Supervisor("Sessions", One, DefaultLimit))
		for _, name := range []string{"1", "2"} {
			p.SpawnActor(worker("User", nil), As(reg.At(name)), Under(sup))
		}
		p.Send(reg.At("2"), add{4})
		p.Send(reg.At("2"), crash{})
		p.Print(fmt.Sprint(ask(p, reg.At("2")), " ", p.Registered(reg)))
		p.Monitor(reg.At("1"))
		p.Send(reg.At("1"), finish{})
		p.Receive(Infinity)
		p.Print(fmt.Sprint(p.Registered(reg)))
	})
	wantLog(t, log, "[User crashed: boom. Sessions restarted it]")
}

func TestNamesAreUnique(t *testing.T) {
	reg := NewRegistry("users")
	fails(t, "User is already registered as users(\"1\")", func(p *Proc) {
		p.SpawnActor(worker("User", nil), As(reg.At("1")))
		p.SpawnActor(worker("User", nil), As(reg.At("1")))
	})
	prints(t, "0", func(p *Proc) {
		p.SpawnActor(worker("User", nil), As(reg.At("1")))
		p.Send(reg.At("1"), finish{})
		until(p, func() bool { return !p.Alive(reg.At("1")) })
		p.SpawnActor(worker("User", nil), As(reg.At("1")))
		p.Print(fmt.Sprint(ask(p, reg.At("1"))))
	})
	fails(t, "a name in `users` cannot be empty", func(p *Proc) { reg.At("") })
}

// Go cannot stop code that never looks. Its supervisor goes on without it.
func TestAnActorThatNeverLooksIsLeftBehind(t *testing.T) {
	reg := NewRegistry("w")
	var free atomic.Bool
	defer free.Store(true)
	out, log, code := play(t, Options{Grace: 20 * time.Millisecond}, func(p *Proc) {
		p.SpawnActor(family(reg, All, DefaultLimit))
		p.Send(reg.At("a"), do{func(*Proc) any {
			for !free.Load() {
				time.Sleep(time.Millisecond)
			}
			return nil
		}})
		p.Send(reg.At("b"), crash{})
		p.Print(fmt.Sprint(ask(p, reg.At("a"))))
	})
	if code != 0 || !strings.Contains(out, "\n0\n") {
		t.Fatal(code, out, log)
	}
	wantLog(t, log, "[a stopped. It did not end within 20 ms and is left behind]")
}

func TestACrashNamesTheLineInSwarm(t *testing.T) {
	fails(t, "main crashed: oh\n  at shop.swr:42", func(p *Proc) {
//line /src/shop.swr:42
		Panic("oh")
	})
}
