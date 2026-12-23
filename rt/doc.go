// Package rt is what every compiled swarm program runs on: actors with bounded
// mailboxes, calls that give up, supervisors, monitors, links and registries,
// and lists and maps that never change.
//
// Every actor is a goroutine, so Go still decides who runs. What Go cannot do
// is done here with help from the compiler:
//
//   - A goroutine cannot be stopped from outside. Compiled functions call
//     [Proc.Enter] and [Proc.Leave], and compiled loops call [Proc.Check], so an
//     actor that has to end notices it, also in the middle of a busy loop.
//   - A stack overflow ends the whole program. Enter counts how deep calls go
//     and crashes only the actor that goes too deep.
//   - An idle service is not a deadlock, and a real one is reported with what
//     everybody waits for. See park in proc.go.
//
// Types are checked by the compiler, so messages travel as any.
package rt
