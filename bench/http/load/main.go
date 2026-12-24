// Asks a server over more and more connections, and then over fewer until none is left.
// Every second it writes a line: second, connections, requests, errors, p50 and p99 in ms.
package main

import (
	"bufio"
	"flag"
	"fmt"
	"io"
	"math"
	"net"
	"net/http"
	"sync/atomic"
	"time"
)

// How long requests took. Every bucket ends 5 % above the one before, and the first is 10 µs.
var took [400]atomic.Int64
var errors atomic.Int64

func bucket(d time.Duration) int {
	return max(0, min(len(took)-1, int(math.Log(float64(d)/1e4)/math.Log(1.05))))
}

func ask(address string, request []byte, stop chan struct{}) {
	var c net.Conn
	var r *bufio.Reader
	for {
		select {
		case <-stop:
			if c != nil {
				c.Close()
			}
			return
		default:
		}
		if c == nil {
			var err error
			if c, err = net.DialTimeout("tcp", address, 5*time.Second); err != nil {
				c = nil
				errors.Add(1)
				time.Sleep(100 * time.Millisecond)
				continue
			}
			r = bufio.NewReader(c)
		}
		start := time.Now()
		c.SetDeadline(start.Add(10 * time.Second))
		_, err := c.Write(request)
		var answer *http.Response
		if err == nil {
			answer, err = http.ReadResponse(r, nil)
		}
		if err == nil {
			_, err = io.Copy(io.Discard, answer.Body)
			answer.Body.Close()
		}
		if err != nil || answer.StatusCode != 200 {
			errors.Add(1)
			c.Close()
			c = nil
			continue
		}
		took[bucket(time.Since(start))].Add(1)
	}
}

func main() {
	address := flag.String("address", "127.0.0.1:8080", "of the server")
	path := flag.String("path", "/", "what to ask for")
	most := flag.Int("most", 1000, "connections at the top")
	step := flag.Int("step", 200, "connections that come or go at once")
	every := flag.Int("every", 3, "seconds between steps")
	rest := flag.Int("rest", 3, "seconds without any connection at the end")
	flag.Parse()
	request := []byte("GET " + *path + " HTTP/1.1\r\nHost: " + *address + "\r\n\r\n")

	var plan []int
	for n := *step; n < *most; n += *step {
		plan = append(plan, n)
	}
	up := len(plan)
	plan = append(plan, *most)
	for i := up - 1; i >= 0; i-- {
		plan = append(plan, plan[i])
	}

	var open []chan struct{}
	second := 0
	next := time.Now()
	report := func(seconds int) {
		for range seconds {
			next = next.Add(time.Second)
			time.Sleep(time.Until(next))
			second++
			var counts [len(took)]int64
			var all int64
			for i := range took {
				counts[i] = took[i].Swap(0)
				all += counts[i]
			}
			at := func(part float64) float64 {
				var seen int64
				for i, n := range counts {
					if seen += n; n > 0 && float64(seen) >= part*float64(all) {
						return 0.01 * math.Pow(1.05, float64(i)+0.5)
					}
				}
				return 0
			}
			fmt.Printf("%d,%d,%d,%d,%.2f,%.2f\n", second, len(open), all, errors.Swap(0), at(0.5), at(0.99))
		}
	}
	for _, n := range plan {
		for len(open) < n {
			stop := make(chan struct{})
			open = append(open, stop)
			go ask(*address, request, stop)
		}
		for len(open) > n {
			close(open[len(open)-1])
			open = open[:len(open)-1]
		}
		report(*every)
	}
	for _, stop := range open {
		close(stop)
	}
	open = nil
	report(*rest)
}
