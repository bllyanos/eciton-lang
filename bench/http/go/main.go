// The same server as ../server.terium, to compare the two, and with WEBSOCKETS=usual or WEBSOCKETS=small as
// ../../websocket/server.terium.
package main

import (
	"encoding/json"
	"io"
	"log"
	"net/http"
	"os"
	"sync"
	"unicode/utf8"

	"github.com/gorilla/websocket"
)

type User struct {
	Name string `json:"name"`
	Age  int    `json:"age"`
}

func sendJSON(w http.ResponseWriter, value any) {
	data, err := json.Marshal(value)
	if err != nil {
		http.Error(w, err.Error(), 500)
		return
	}
	w.Header().Set("Content-Type", "application/json")
	w.Write(data)
}

// Gives back every text. With `small` buffers a silent connection needs less memory.
func echoes(kind string) http.HandlerFunc {
	upgrader := websocket.Upgrader{CheckOrigin: func(*http.Request) bool { return true }}
	if kind == "small" {
		upgrader.ReadBufferSize, upgrader.WriteBufferSize, upgrader.WriteBufferPool = 512, 512, &sync.Pool{}
	}
	return func(w http.ResponseWriter, r *http.Request) {
		c, err := upgrader.Upgrade(w, r, nil)
		if err != nil {
			return
		}
		defer c.Close()
		for {
			kind, text, err := c.ReadMessage()
			if err != nil || c.WriteMessage(kind, text) != nil {
				return
			}
		}
	}
}

func main() {
	if kind := os.Getenv("WEBSOCKETS"); kind != "" {
		log.Fatal(http.ListenAndServe(":18210", echoes(kind)))
	}
	mux := http.NewServeMux()
	mux.HandleFunc("GET /{$}", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/plain; charset=utf-8")
		io.WriteString(w, "hello")
	})
	mux.HandleFunc("GET /users/{name}", func(w http.ResponseWriter, r *http.Request) {
		name := r.PathValue("name")
		sendJSON(w, User{name, utf8.RuneCountInString(name)})
	})
	mux.HandleFunc("POST /echo", func(w http.ResponseWriter, r *http.Request) {
		body, err := io.ReadAll(r.Body)
		var value any
		if err == nil {
			err = json.Unmarshal(body, &value)
		}
		if err != nil {
			http.Error(w, err.Error(), 400)
			return
		}
		sendJSON(w, value)
	})
	log.Fatal(http.ListenAndServe("127.0.0.1:18202", mux))
}
