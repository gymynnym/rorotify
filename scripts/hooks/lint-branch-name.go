package main

import (
	"bufio"
	"fmt"
	"io"
	"regexp"
	"strings"
)

var (
	releaseBranchPattern = regexp.MustCompile(`^release/(client|server)-v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*))?$`)
	topicBranchPattern   = regexp.MustCompile(`^(feature|fix|perf|hotfix|docs|chore|refactor|ci|build|test)/[a-z0-9]+([._-][a-z0-9]+)*(/[a-z0-9]+([._-][a-z0-9]+)*)*$`)
)

func checkPushBranches(remote string, input io.Reader) error {
	if remote != "origin" {
		return nil
	}
	var invalid []string
	scanner := bufio.NewScanner(input)
	for scanner.Scan() {
		fields := strings.Fields(scanner.Text())
		if len(fields) < 4 {
			continue
		}
		localRef, localSHA, remoteRef := fields[0], fields[1], fields[2]
		if localRef == "(delete)" || isZeroOID(localSHA) {
			continue
		}
		branch, ok := strings.CutPrefix(remoteRef, "refs/heads/")
		if !ok {
			continue
		}
		if !isValidBranchName(branch) {
			invalid = append(invalid, branch)
		}
	}
	if err := scanner.Err(); err != nil {
		return err
	}
	if len(invalid) > 0 {
		return fmt.Errorf(
			"invalid branch name(s) for origin push: %s\nallowed: master, release/(client|server)-vX.Y[.Z], or (feature|fix|perf|hotfix|docs|chore|refactor|ci|build|test)/<slug>",
			strings.Join(invalid, ", "),
		)
	}
	return nil
}

func isValidBranchName(branch string) bool {
	return branch == "master" || releaseBranchPattern.MatchString(branch) || topicBranchPattern.MatchString(branch)
}

func isZeroOID(oid string) bool {
	if len(oid) != 40 && len(oid) != 64 {
		return false
	}
	for i := range oid {
		if oid[i] != '0' {
			return false
		}
	}
	return true
}
