package main

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

func TestValidateMarkdownIndexContent(t *testing.T) {
	validEn := "# Feature\n\n" +
		"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
		"Connects the feature guides in this folder.\n\n" +
		"- [Alpha](alpha.md)\n" +
		"- [Beta](sub/_index.md)\n"

	if failures := validateMarkdownIndexContent("docs/features/sample/_index.md", []byte(validEn), []string{"alpha.md", "sub/_index.md"}); len(failures) > 0 {
		t.Fatalf("expected valid index to pass, got: %v", failures)
	}

	validKo := "# \uae30\ub2a5\n\n" +
		"[English](_index.md) / [\ud55c\uad6d\uc5b4](_index.ko-KR.md)\n\n" +
		"\uc774 \ud3f4\ub354\uc758 \uae30\ub2a5 \ubb38\uc11c\ub97c \uc5f0\uacb0\ud55c\ub2e4.\n\n" +
		"- [\uc54c\ud30c](alpha.ko-KR.md)\n"

	if failures := validateMarkdownIndexContent("docs/features/sample/_index.ko-KR.md", []byte(validKo), []string{"alpha.ko-KR.md"}); len(failures) > 0 {
		t.Fatalf("expected valid Korean index to pass, got: %v", failures)
	}

	cases := []struct {
		name     string
		rel      string
		content  string
		expected []string
		wantSub  string
	}{
		{
			name: "missing description block",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
				"- [Alpha](alpha.md)\n",
			wantSub: "exactly 4 blocks",
		},
		{
			name:    "extra section and paragraph",
			rel:     "docs/features/sample/_index.md",
			content: validEn + "\n## Details\n\nExtra explanation.\n",
			wantSub: "exactly 4 blocks",
		},
		{
			name: "code block not allowed",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
				"Short description.\n\n" +
				"```sh\nmise run test\n```\n\n" +
				"- [Alpha](alpha.md)\n",
			wantSub: "exactly 4 blocks",
		},
		{
			name: "multi-sentence description",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
				"First sentence. Second sentence.\n\n" +
				"- [Alpha](alpha.md)\n",
			wantSub: "single sentence",
		},
		{
			name: "multi-line description",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
				"First line\nsecond line.\n\n" +
				"- [Alpha](alpha.md)\n",
			wantSub: "single line",
		},
		{
			name: "link inside description",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
				"Uses [Alpha](alpha.md) directly.\n\n" +
				"- [Alpha](alpha.md)\n",
			wantSub: "must not contain links",
		},
		{
			name: "extra text in bullet item",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
				"Short description.\n\n" +
				"- [Alpha](alpha.md): extra explanation\n",
			wantSub: "without extra text",
		},
		{
			name: "same-file fragment link",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[English](_index.md) / [Korean](_index.ko-KR.md)\n\n" +
				"Short description.\n\n" +
				"- [Section](#section)\n",
			wantSub: "without a #fragment",
		},
		{
			name: "locale mismatch in feature link",
			rel:  "docs/features/sample/_index.ko-KR.md",
			content: "# \uae30\ub2a5\n\n" +
				"[English](_index.md) / [\ud55c\uad6d\uc5b4](_index.ko-KR.md)\n\n" +
				"\ud55c \uc904 \uc124\uba85\uc774\ub2e4.\n\n" +
				"- [\uc54c\ud30c](alpha.md)\n",
			wantSub: "does not match index locale",
		},
		{
			name:     "missing sibling file link",
			rel:      "docs/features/sample/_index.md",
			content:  validEn,
			expected: []string{"alpha.md", "gamma.md", "sub/_index.md"},
			wantSub:  "missing link to gamma.md",
		},
		{
			name: "missing self link in language switcher",
			rel:  "docs/features/sample/_index.md",
			content: "# Feature\n\n" +
				"[Korean](_index.ko-KR.md) / [Japanese](_index.ja-JP.md)\n\n" +
				"Short description.\n\n" +
				"- [Alpha](alpha.md)\n",
			wantSub: "must include a link to _index.md",
		},
	}

	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			failures := validateMarkdownIndexContent(tc.rel, []byte(tc.content), tc.expected)
			joined := strings.Join(failures, "\n")
			if !strings.Contains(joined, tc.wantSub) {
				t.Fatalf("expected failure containing %q, got:\n%s", tc.wantSub, joined)
			}
		})
	}
}

func TestCheckMarkdownIndexRepository(t *testing.T) {
	root := t.TempDir()
	if output, err := exec.Command("git", "init", "-q", root).CombinedOutput(); err != nil {
		t.Fatalf("failed to initialize temporary repository: %v\n%s", err, output)
	}

	mustWrite := func(rel, content string) {
		t.Helper()
		full := filepath.Join(root, filepath.FromSlash(rel))
		if err := os.MkdirAll(filepath.Dir(full), 0o750); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(full, []byte(content), 0o600); err != nil {
			t.Fatal(err)
		}
	}

	mustWrite("docs/features/sample/_index.md", "# Sample\n\n[English](_index.md) / [Korean](_index.ko-KR.md)\n\nSummarizes sample features.\n\n- [Alpha](alpha.md)\n- [Child](child/_index.md)\n")
	mustWrite("docs/features/sample/_index.ko-KR.md", "# \uc0d8\ud50c\n\n[English](_index.md) / [\ud55c\uad6d\uc5b4](_index.ko-KR.md)\n\n\uc0d8\ud50c \uae30\ub2a5\uc744 \uc694\uc57d\ud55c\ub2e4.\n\n- [\uc54c\ud30c](alpha.ko-KR.md)\n- [\ud558\uc704](child/_index.ko-KR.md)\n")
	mustWrite("docs/features/sample/alpha.md", "# Alpha\n")
	mustWrite("docs/features/sample/alpha.ko-KR.md", "# \uc54c\ud30c\n")
	mustWrite("docs/features/sample/child/_index.md", "# Child\n\n[English](_index.md) / [Korean](_index.ko-KR.md)\n\nSummarizes child features.\n\n- [Detail](detail.md)\n")
	mustWrite("docs/features/sample/child/_index.ko-KR.md", "# \ud558\uc704\n\n[English](_index.md) / [\ud55c\uad6d\uc5b4](_index.ko-KR.md)\n\n\ud558\uc704 \uae30\ub2a5\uc744 \uc694\uc57d\ud55c\ub2e4.\n\n- [\uc138\ubd80](detail.ko-KR.md)\n")
	mustWrite("docs/features/sample/child/detail.md", "# Detail\n")
	mustWrite("docs/features/sample/child/detail.ko-KR.md", "# \uc138\ubd80\n")

	if err := checkMarkdownIndex(root); err != nil {
		t.Fatalf("expected valid repository index files to pass, got: %v", err)
	}

	mustWrite("docs/features/sample/unlinked.md", "# Unlinked\n")
	err := checkMarkdownIndex(root)
	if err == nil || !strings.Contains(err.Error(), "missing link to unlinked.md") {
		t.Fatalf("expected unlinked sibling file to fail validation, got: %v", err)
	}
}
