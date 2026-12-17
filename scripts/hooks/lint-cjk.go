package main

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"
)

func isAllowedCJKPath(rel string) bool {
	normalized := strings.TrimPrefix(filepath.ToSlash(rel), "./")
	parts := strings.Split(normalized, "/")
	if len(parts) < 2 {
		return false
	}
	base := strings.ToLower(parts[len(parts)-1])
	if (parts[0] == "docs" || parts[0] == "scripts") && isLocalizedCJKMarkdown(base) {
		return true
	}
	ext := strings.ToLower(filepath.Ext(base))
	return parts[len(parts)-2] == "locales" && ext == ".yml"
}

func isLocalizedCJKMarkdown(base string) bool {
	return strings.HasSuffix(base, ".ko-kr.md") ||
		strings.HasSuffix(base, ".ja-jp.md") ||
		strings.HasSuffix(base, ".zh-cn.md")
}

func isCJK(r rune) bool {
	if unicode.Is(unicode.Hangul, r) ||
		unicode.Is(unicode.Han, r) ||
		unicode.Is(unicode.Hiragana, r) ||
		unicode.Is(unicode.Katakana, r) ||
		unicode.Is(unicode.Bopomofo, r) {
		return true
	}
	switch {
	case r >= 0x2E80 && r <= 0x2FDF: // CJK Radicals Supplement, Kangxi Radicals
		return true
	case r >= 0x3000 && r <= 0x303F: // CJK Symbols and Punctuation
		return true
	case r >= 0x3190 && r <= 0x319F: // Kanbun
		return true
	case r >= 0x31C0 && r <= 0x33FF: // CJK Strokes, Enclosed CJK, CJK Compatibility
		return true
	case r >= 0xFE30 && r <= 0xFE4F: // CJK Compatibility Forms
		return true
	case r >= 0xFF00 && r <= 0xFFEF: // Halfwidth and Fullwidth Forms
		return true
	default:
		return false
	}
}

func isBinary(data []byte) bool {
	sample := data
	if len(sample) > 8192 {
		sample = sample[:8192]
	}
	return bytes.IndexByte(sample, 0) >= 0
}

func findCJKInLine(line string) (int, rune, bool) {
	col := 1
	for _, r := range line {
		if isCJK(r) {
			return col, r, true
		}
		col++
	}
	return 0, 0, false
}

func checkCJKContent(rel string, data []byte) []string {
	if isBinary(data) {
		return nil
	}
	var failures []string
	lines := strings.Split(string(data), "\n")
	for index, raw := range lines {
		line := strings.TrimSuffix(raw, "\r")
		if col, r, found := findCJKInLine(line); found {
			failures = append(failures, fmt.Sprintf("%s:%d:%d: disallowed CJK character U+%04X", rel, index+1, col, r))
		}
	}
	return failures
}

func checkCJKPolicy(root string) error {
	command := exec.Command("git", "ls-files", "--cached", "--others", "--exclude-standard", "-z")
	command.Dir = root
	output, err := command.Output()
	if err != nil {
		return fmt.Errorf("failed to list files for CJK validation: %w", err)
	}
	var failures []string
	for _, name := range strings.Split(string(output), "\x00") {
		if name == "" {
			continue
		}
		rel := filepath.ToSlash(name)
		if isAllowedCJKPath(rel) {
			continue
		}
		if col, r, found := findCJKInLine(rel); found {
			failures = append(failures, fmt.Sprintf("%s:0:%d: disallowed CJK character U+%04X in path", rel, col, r))
		}
		path := filepath.Join(root, filepath.FromSlash(rel))
		info, err := os.Lstat(path)
		if os.IsNotExist(err) {
			continue
		}
		if err != nil {
			return err
		}
		if !info.Mode().IsRegular() {
			continue
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		if !utf8.Valid(data) && isBinary(data) {
			continue
		}
		failures = append(failures, checkCJKContent(rel, data)...)
	}
	if len(failures) > 0 {
		slices.Sort(failures)
		return fmt.Errorf("CJK policy validation failed (CJK is only allowed in localized {docs,scripts}/**/*.{ko-KR,ja-JP,zh-CN}.md and **/locales/*.yml)\n%s", strings.Join(failures, "\n"))
	}
	return nil
}
