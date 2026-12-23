package rt

import (
	"fmt"
	"runtime"
	"runtime/debug"
	"strings"
)

// Crash is a mistake in the program. It ends the actor it happens in and cannot be caught.
type Crash struct{ Message string }

func (c *Crash) Error() string { return c.Message }

// Panic crashes the running actor. It is `panic(...)` in swarm.
func Panic(format string, args ...any) {
	panic(&Crash{fmt.Sprintf(format, args...)})
}

type (
	exitSignal struct{} // unwinds an actor that was told to end
	stopSignal struct{} // `stop` in swarm
)

// howItEnded says how a life ended. value is what recover returned; it has to be
// called while the stack of the panic is still there.
func howItEnded(value any) (reason string, failed bool, where string) {
	switch v := value.(type) {
	case nil, stopSignal:
		return Normal, false, ""
	case *Crash:
		return v.Message, true, swarmLine()
	default:
		// Compiled code should never get here, so say where it was in Go.
		return fmt.Sprintf("internal error: %v\n%s", v, debug.Stack()), true, swarmLine()
	}
}

// swarmLine finds the innermost line of a .swr file on the stack. The compiler
// names those files with //line.
func swarmLine() string {
	pcs := make([]uintptr, 64)
	frames := runtime.CallersFrames(pcs[:runtime.Callers(3, pcs)])
	for {
		f, more := frames.Next()
		if strings.HasSuffix(f.File, ".swr") {
			return fmt.Sprintf("%s:%d", f.File[strings.LastIndexByte(f.File, '/')+1:], f.Line)
		}
		if !more {
			return ""
		}
	}
}
