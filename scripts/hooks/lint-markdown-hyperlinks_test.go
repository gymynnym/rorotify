package main

import (
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

func TestMarkdownLinks(t *testing.T) {
	source := "# \ud55c\uae00 \uc81c\ubaa9\n\n# \ud55c\uae00 \uc81c\ubaa9\n\n# **Emphasis** `code`\n\n" +
		"[Inline](docs/a_(b).md)\n\n[Reference][\ubb38\uc11c]\n\n[\ubb38\uc11c]: <docs/\uacf5\ubc31 \ubb38\uc11c.md>\n\n" +
		"![Image](cover.png)\n\n<https://example.com>\n\n" +
		"<a href=\"page.html\" id=\"custom\">Link</a>\n\n" +
		"`[code](ignored.md)`\n\n```md\n[Example](also-ignored.md)\n```\n"
	doc, err := parseMarkdown([]byte(source))
	if err != nil {
		t.Fatal(err)
	}
	expected := []string{"docs/a_(b).md", "docs/%EA%B3%B5%EB%B0%B1%20%EB%AC%B8%EC%84%9C.md", "cover.png", "https://example.com", "page.html"}
	if !slices.Equal(doc.links, expected) {
		t.Fatalf("unexpected extracted links: %v", doc.links)
	}
	for _, anchor := range []string{"\ud55c\uae00-\uc81c\ubaa9", "\ud55c\uae00-\uc81c\ubaa9-1", "emphasis-code", "custom"} {
		if !doc.anchors[anchor] {
			t.Errorf("missing anchor: %s", anchor)
		}
	}
}

func TestLocalTargets(t *testing.T) {
	root := t.TempDir()
	path := filepath.Join(root, "\ud55c\uae00 \ubb38\uc11c.md")
	if err := os.WriteFile(path, []byte("# \ud55c\uae00 \uc81c\ubaa9\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, test := range []struct {
		name    string
		target  string
		wantErr bool
	}{
		{"encoded path", "%ED%95%9C%EA%B8%80%20%EB%AC%B8%EC%84%9C.md#\ud55c\uae00-\uc81c\ubaa9", false},
		{"same document", "#\ud55c\uae00-\uc81c\ubaa9", false},
		{"repository root path", "/\ud55c\uae00%20\ubb38\uc11c.md#\ud55c\uae00-\uc81c\ubaa9", false},
		{"missing path", "missing.md", true},
		{"missing anchor", "#\uc5c6\ub294-\uc81c\ubaa9", true},
		{"outside repository", "../outside.md", true},
	} {
		t.Run(test.name, func(t *testing.T) {
			target, err := url.Parse(test.target)
			if err != nil {
				t.Fatal(err)
			}
			err = checkLocal(root, path, target, newDocumentCache())
			if (err != nil) != test.wantErr {
				t.Fatalf("unexpected validation result: %v", err)
			}
		})
	}
}

func TestExternalURLFormats(t *testing.T) {
	for _, test := range []struct {
		target  string
		wantErr bool
	}{
		{"https://unreachable.invalid/#\uc5c6\ub294-\uc575\ucee4", false},
		{"https://example.com:8443/path?query=value#heading", false},
		{"https://[::1]:8080/", false},
		{"https://\ud55c\uae00.example/", false},
		{"mailto:user@example.com", false},
		{"https:///missing-host", true},
		{"https:missing-host", true},
		{"https://example..com", true},
		{"https://-example.com", true},
		{"https://example.com:99999", true},
		{"https://example.com:", true},
		{"https://example.com/%invalid", true},
		{"mailto:invalid", true},
	} {
		t.Run(test.target, func(t *testing.T) {
			target, err := url.Parse(test.target)
			if err == nil {
				err = checkExternal(target)
			}
			if (err != nil) != test.wantErr {
				t.Fatalf("unexpected URL format validation result: %v", err)
			}
		})
	}
}

func TestRepositoryLinks(t *testing.T) {
	root := t.TempDir()
	if output, err := exec.Command("git", "init", "-q", root).CombinedOutput(); err != nil {
		t.Fatalf("failed to initialize temporary repository: %v\n%s", err, output)
	}
	path := filepath.Join(root, "\ubb38\uc11c.md")
	valid := "# \uc81c\ubaa9\n\n[Internal](#\uc81c\ubaa9)\n\n[External](https://unreachable.invalid/#\uc5c6\ub294-\uc575\ucee4)\n"
	if err := os.WriteFile(path, []byte(valid), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := checkMarkdownHyperlinks(root); err != nil {
		t.Fatalf("valid link validation failed: %v", err)
	}
	brokenFormatting := "# Guide\n\n**[link](#guide)**\uc744\n"
	if err := os.WriteFile(path, []byte(brokenFormatting), 0o600); err != nil {
		t.Fatal(err)
	}
	err := checkMarkdownHyperlinks(root)
	if err == nil || !strings.Contains(err.Error(), filepath.Base(path)+":3:17: unrendered Markdown delimiter") {
		t.Fatalf("failed to locate unrendered delimiters: %v", err)
	}
	invalid := valid + "\n[Missing](missing.md)\n\n[Malformed URL](https:///missing-host)\n"
	if err := os.WriteFile(path, []byte(invalid), 0o600); err != nil {
		t.Fatal(err)
	}
	err = checkMarkdownHyperlinks(root)
	if err == nil || !strings.Contains(err.Error(), "missing.md") || !strings.Contains(err.Error(), "URL target is missing") {
		t.Fatalf("failed to detect broken links: %v", err)
	}
}

func TestSharedLinkTargets(t *testing.T) {
	root := t.TempDir()
	if output, err := exec.Command("git", "init", "-q", root).CombinedOutput(); err != nil {
		t.Fatalf("failed to initialize temporary repository: %v\n%s", err, output)
	}
	for name, content := range map[string]string{
		"a.md":       "# Alpha\n\n[Beta](b.markdown#beta) [Page](page.html#shared) [Missing](b.markdown#missing)\n",
		"b.markdown": "# Beta\n\n[Alpha](a.md#alpha) [Page](page.html#shared) [Missing](page.html#missing)\n",
		"page.html":  `<a id="shared" href="not-a-markdown-source.md">Shared</a>`,
	} {
		if err := os.WriteFile(filepath.Join(root, name), []byte(content), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	want := "Markdown validation failed\na.md → b.markdown#missing: anchor #missing does not exist\nb.markdown → page.html#missing: anchor #missing does not exist"
	if err := checkMarkdownHyperlinks(root); err == nil || err.Error() != want {
		t.Fatalf("unexpected link diagnostics: %v", err)
	}
}
