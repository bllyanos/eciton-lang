// The same server as ../server.swr, to compare the two.
package main

import (
	"encoding/json"
	"io"
	"log"
	"net/http"
	"unicode/utf8"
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

func main() {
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
