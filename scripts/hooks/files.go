package main

import (
	"fmt"
	"os/exec"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
	"sync"
)

func repositoryFiles(root, validation string, include func(string) bool) ([]string, error) {
	command := exec.Command("git", "ls-files", "--cached", "--others", "--exclude-standard", "-z")
	command.Dir = root
	output, err := command.Output()
	if err != nil {
		return nil, fmt.Errorf("failed to list files for %s: %w", validation, err)
	}
	var paths []string
	for name := range strings.SplitSeq(string(output), "\x00") {
		rel := filepath.ToSlash(name)
		if rel != "" && include(rel) {
			paths = append(paths, rel)
		}
	}
	return paths, nil
}

func checkFiles(paths []string, check func(string) ([]string, error)) ([]string, error) {
	workers := min(len(paths), runtime.GOMAXPROCS(0))
	jobs := make(chan int, workers)
	failures := make([][]string, len(paths))
	errs := make([]error, len(paths))
	var group sync.WaitGroup
	for range workers {
		group.Go(func() {
			for i := range jobs {
				failures[i], errs[i] = check(paths[i])
			}
		})
	}
	for i := range paths {
		jobs <- i
	}
	close(jobs)
	group.Wait()

	for _, err := range errs {
		if err != nil {
			return nil, err
		}
	}
	issues := slices.Concat(failures...)
	slices.Sort(issues)
	return issues, nil
}
