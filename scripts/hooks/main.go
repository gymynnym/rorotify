package main

import (
	"fmt"
	"os"
	"os/exec"
	"strings"
)

func main() {
	if len(os.Args) < 2 {
		fmt.Fprintln(os.Stderr, "usage: hooks <markdown-hyperlinks|markdown-index|cjk|branch-name>")
		os.Exit(1)
	}
	if os.Args[1] == "branch-name" {
		remote := ""
		if len(os.Args) >= 3 {
			remote = os.Args[2]
		}
		if err := checkPushBranches(remote, os.Stdin); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		fmt.Println("Branch name validation passed")
		return
	}
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: hooks <markdown-hyperlinks|markdown-index|cjk|branch-name>")
		os.Exit(1)
	}
	output, err := exec.Command("git", "rev-parse", "--show-toplevel").Output()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	root := strings.TrimSpace(string(output))

	var success string
	switch os.Args[1] {
	case "markdown-hyperlinks":
		err = checkMarkdownHyperlinks(root)
		success = "Markdown link and inline formatting validation passed"
	case "markdown-index":
		err = checkMarkdownIndex(root)
		success = "Markdown index validation passed"
	case "cjk":
		err = checkCJKPolicy(root)
		success = "CJK policy validation passed"
	default:
		err = fmt.Errorf("unknown hook check: %s", os.Args[1])
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fmt.Println(success)
}
