package main

import (
	"fmt"
	"io"
	"os"
	"os/exec"
	"strings"

	"github.com/gymynnym/rorotify/scripts/bundle/internal/release"
	"golang.org/x/mod/semver"
)

func main() {
	if len(os.Args) != 4 {
		fmt.Fprintln(os.Stderr, "usage: notes TAG OWNER/REPO FILE")
		os.Exit(1)
	}
	if err := generate(os.Args[1], os.Args[2], os.Args[3]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func generate(name, repo, path string) error {
	tag, err := release.Parse(name)
	if err != nil {
		return err
	}
	published, err := io.ReadAll(os.Stdin)
	if err != nil {
		return err
	}
	merged, err := git("tag", "--merged", "HEAD")
	if err != nil {
		return err
	}
	previous, latest := history(tag, strings.Fields(string(published)), strings.Fields(merged))
	log, err := git(gitLogArgs(previous)...)
	if err != nil {
		return err
	}
	if err := os.WriteFile(path, []byte(notes(tag, repo, previous, log)), 0o644); err != nil {
		return err
	}
	product := map[string]string{"client": "Client", "server": "Server"}[tag.Product]
	fmt.Printf("title=Rorotify %s %s\nlatest=%t\nprerelease=%t\n", product, tag.Version, latest, semver.Prerelease(tag.Version) != "")
	return nil
}

func gitLogArgs(previous string) []string {
	revision := "HEAD"
	if previous != "" {
		revision = "refs/tags/" + previous + "..HEAD"
	}
	return []string{"log", "--no-merges", "--format=%h %s", revision}
}

func git(args ...string) (string, error) {
	cmd := exec.Command("git", args...)
	cmd.Dir = "../.."
	cmd.Stderr = os.Stderr
	out, err := cmd.Output()
	return string(out), err
}

func history(tag release.Tag, published, merged []string) (previous string, latest bool) {
	ancestors := make(map[string]bool)
	for _, name := range merged {
		ancestors[name] = true
	}
	stable := semver.Prerelease(tag.Version) == ""
	latest = tag.Product == "client" && stable
	var best string
	for _, name := range published {
		candidate, err := release.Parse(name)
		if err != nil {
			if !semver.IsValid(name) {
				continue
			}
			candidate = release.Tag{Product: "client", Version: name}
		}
		if candidate.Product != tag.Product || stable && semver.Prerelease(candidate.Version) != "" {
			continue
		}
		order := semver.Compare(candidate.Version, tag.Version)
		if order > 0 {
			latest = false
		}
		if order < 0 && ancestors[name] && semver.Compare(candidate.Version, best) > 0 {
			previous, best = name, candidate.Version
		}
	}
	return previous, latest
}

func notes(tag release.Tag, repo, previous, log string) string {
	groups := make(map[string][]string)
	for _, line := range strings.Split(log, "\n") {
		hash, subject, ok := strings.Cut(line, " ")
		if !ok {
			continue
		}
		prefix, description, conventional := strings.Cut(subject, ": ")
		kind, _, _ := strings.Cut(prefix, "(")
		group := map[string]string{"feat": "Features", "fix": "Bug fixes", "perf": "Performance"}[strings.TrimSuffix(kind, "!")]
		if group == "" || !conventional {
			group = "Other changes"
		} else {
			subject = description
		}
		groups[group] = append(groups[group], fmt.Sprintf("- %s (%s)", subject, hash))
	}
	var out strings.Builder
	for _, group := range []string{"Features", "Bug fixes", "Performance", "Other changes"} {
		if items := groups[group]; len(items) > 0 {
			fmt.Fprintf(&out, "## %s\n\n%s\n\n", group, strings.Join(items, "\n"))
		}
	}
	out.WriteString("## Compatibility\n\nGam uses `/v1/connect`. Client and server versions are independent.\n\n")
	fmt.Fprintf(&out, "## Downloads\n\nChoose the `%s.zip` archive for your platform and verify it against `SHA256SUMS.txt`.\n", tag.Stem("<os>-<arch>"))
	if previous != "" {
		fmt.Fprintf(&out, "\n[Full repository comparison](https://github.com/%s/compare/%s...%s)\n", repo, previous, tag)
	}
	return out.String()
}
