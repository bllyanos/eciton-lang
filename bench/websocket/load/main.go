// Asks an echo server over many WebSockets, each as soon as it has its answer.
//
//	load -c 1000 -d 5s 127.0.0.1:18210
//
// Prints: echoes per second, p50 and p99 in µs, and how many connections failed.
package main

import (
	"bufio"
	"flag"
	"fmt"
	"io"
	"math"
	"net"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

// How long echoes took. Every bucket ends 5 % above the one before, and the first is 1 µs.
var took [400]atomic.Int64
var counts, failed atomic.Int64

func bucket(d time.Duration) int {
	return max(0, min(len(took)-1, int(math.Log(float64(d)/1e3)/math.Log(1.05))))
}

func open(address string) (net.Conn, *bufio.Reader, error) {
	c, err := net.DialTimeout("tcp", address, 5*time.Second)
	if err != nil {
		return nil, nil, err
	}
	fmt.Fprintf(c, "GET / HTTP/1.1\r\nhost: h\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 13\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")
	r := bufio.NewReaderSize(c, 512)
	first, err := r.ReadString('\n')
	if err == nil && !strings.Contains(first, "101") {
		err = fmt.Errorf("no WebSocket: %s", first)
	}
	for err == nil {
		var line string
		if line, err = r.ReadString('\n'); line == "\r\n" {
			return c, r, nil
		}
	}
	return nil, nil, err
}

func main() {
	n := flag.Int("c", 1000, "connections")
	d := flag.Duration("d", 5*time.Second, "how long, after a second to get warm")
	flag.Parse()
	var all sync.WaitGroup
	var measures atomic.Bool
	start := make(chan struct{})
	text := []byte("hello, this is a text")
	// A frame with a mask of zeros, so the text stays as it is.
	frame := append([]byte{0x81, 0x80 | byte(len(text)), 0, 0, 0, 0}, text...)
	var ready sync.WaitGroup
	for range *n {
		ready.Add(1)
		all.Add(1)
		go func() {
			defer all.Done()
			c, r, err := open(flag.Arg(0))
			ready.Done()
			if err != nil {
				failed.Add(1)
				return
			}
			<-start
			got := make([]byte, len(text))
			for {
				began := time.Now()
				if _, err := c.Write(frame); err != nil {
					failed.Add(1)
					return
				}
				for {
					var head [2]byte
					if _, err := io.ReadFull(r, head[:]); err != nil {
						failed.Add(1)
						return
					}
					if head[0] == 0x81 {
						break
					}
					r.Discard(int(head[1])) // a ping
				}
				if _, err := io.ReadFull(r, got); err != nil || string(got) != string(text) {
					failed.Add(1)
					return
				}
				if measures.Load() {
					counts.Add(1)
					took[bucket(time.Since(began))].Add(1)
				}
			}
		}()
		if *n > 100 {
			time.Sleep(20 * time.Microsecond)
		}
	}
	ready.Wait()
	close(start)
	time.Sleep(time.Second)
	measures.Store(true)
	time.Sleep(*d)
	measures.Store(false)
	total := counts.Load()
	at := func(part float64) float64 {
		var seen int64
		for i := range took {
			if seen += took[i].Load(); float64(seen) >= part*float64(total) {
				return math.Pow(1.05, float64(i+1))
			}
		}
		return 0
	}
	fmt.Printf("%.0f %.0f %.0f %d\n", float64(total)/d.Seconds(), at(0.5), at(0.99), failed.Load())
}

