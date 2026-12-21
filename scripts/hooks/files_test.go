package main

import (
	"errors"
	"runtime"
	"slices"
	"testing"
	"testing/synctest"
)

func TestCheckFilesWorkerLimit(t *testing.T) {
	previous := runtime.GOMAXPROCS(2)
	defer runtime.GOMAXPROCS(previous)

	synctest.Test(t, func(t *testing.T) {
		paths := []string{"c.md", "b.md", "a.md"}
		started := make(chan string, len(paths))
		release := make(chan struct{})
		done := make(chan []string)
		go func() {
			issues, err := checkFiles(paths, func(path string) ([]string, error) {
				started <- path
				<-release
				return []string{path}, nil
			})
			if err != nil {
				t.Error(err)
			}
			done <- issues
		}()

		synctest.Wait()
		if len(started) != 2 {
			t.Errorf("expected two concurrent checks, got %d", len(started))
		}
		close(release)
		if issues := <-done; !slices.Equal(issues, []string{"a.md", "b.md", "c.md"}) {
			t.Errorf("unexpected diagnostics: %v", issues)
		}
	})
}

func TestCheckFilesReturnsFirstInputError(t *testing.T) {
	_, err := checkFiles([]string{"z.md", "a.md"}, func(path string) ([]string, error) {
		return nil, errors.New(path)
	})
	if err == nil || err.Error() != "z.md" {
		t.Fatalf("unexpected file error: %v", err)
	}
}
