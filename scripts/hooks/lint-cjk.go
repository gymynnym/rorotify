package main

import (
	"bufio"
	"bytes"
	"fmt"
	"io"
	"os"
	"path/filepath"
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

func findCJKInLine(line string) (int, rune, bool) {
	col := 1
	for _, r := range line {
		if r >= utf8.RuneSelf && isCJK(r) {
			return col, r, true
		}
		col++
	}
	return 0, 0, false
}

func checkCJKFile(root, rel string) ([]string, error) {
	var failures []string
	if col, r, found := findCJKInLine(rel); found {
		failures = append(failures, fmt.Sprintf("%s:0:%d: disallowed CJK character U+%04X in path", rel, col, r))
	}
	path := filepath.Join(root, filepath.FromSlash(rel))
	info, err := os.Lstat(path)
	if os.IsNotExist(err) {
		return failures, nil
	}
	if err != nil {
		return nil, err
	}
	if !info.Mode().IsRegular() {
		return failures, nil
	}
	file, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer file.Close()

	const sampleSize = 8192
	reader := bufio.NewReaderSize(file, sampleSize)
	sample, err := reader.Peek(sampleSize)
	if err != nil && err != io.EOF {
		return nil, err
	}
	if bytes.IndexByte(sample, 0) >= 0 {
		return failures, nil
	}
	for number := 1; ; number++ {
		line, err := reader.ReadString('\n')
		if err != nil && err != io.EOF {
			return nil, err
		}
		if col, r, found := findCJKInLine(line); found {
			failures = append(failures, fmt.Sprintf("%s:%d:%d: disallowed CJK character U+%04X", rel, number, col, r))
		}
		if err == io.EOF {
			return failures, nil
		}
	}
}

func checkCJKPolicy(root string) error {
	paths, err := repositoryFiles(root, "CJK validation", func(rel string) bool {
		return !isAllowedCJKPath(rel)
	})
	if err != nil {
		return err
	}
	failures, err := checkFiles(paths, func(rel string) ([]string, error) {
		return checkCJKFile(root, rel)
	})
	if err != nil {
		return err
	}
	if len(failures) > 0 {
		return fmt.Errorf("CJK policy validation failed (CJK is only allowed in localized {docs,scripts}/**/*.{ko-KR,ja-JP,zh-CN}.md and **/locales/*.yml)\n%s", strings.Join(failures, "\n"))
	}
	return nil
}
