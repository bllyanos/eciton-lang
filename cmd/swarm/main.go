// Command swarm is the one tool of the language. So far it only reads programs.
package main

import (
	"errors"
	"fmt"
	"os"

	"github.com/bllyanos/swarmlang/syntax"
)

const usage = `usage:
  swarm parse [--json] file.swr ...    checks the syntax and shows what is in a file`

func main() {
	args := os.Args[1:]
	if len(args) < 2 || args[0] != "parse" {
		fmt.Fprintln(os.Stderr, usage)
		os.Exit(2)
	}
	files, asJSON := args[1:], false
	if files[0] == "--json" {
		files, asJSON = files[1:], true
	}
	if len(files) == 0 {
		fmt.Fprintln(os.Stderr, usage)
		os.Exit(2)
	}
	failed := false
	for _, file := range files {
		if err := parse(file, asJSON); err != nil {
			fmt.Fprintln(os.Stderr, err)
			failed = true
		}
	}
	if failed {
		os.Exit(1)
	}
}

func parse(file string, asJSON bool) error {
	code, err := os.ReadFile(file)
	if err != nil {
		return err
	}
	program, err := syntax.Parse(string(code))
	if mistake := (*syntax.Error)(nil); errors.As(err, &mistake) {
		return errors.New(mistake.Show(file, string(code)))
	}
	if asJSON {
		tree, err := program.JSON()
		if err != nil {
			return err
		}
		fmt.Println(string(tree))
		return nil
	}
	fmt.Println(file)
	for _, line := range program.Outline() {
		fmt.Println("  " + line)
	}
	return nil
}
