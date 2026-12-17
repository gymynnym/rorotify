package main

import (
	"fmt"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"unicode"

	"github.com/yuin/goldmark"
	"github.com/yuin/goldmark/ast"
	"github.com/yuin/goldmark/extension"
	"github.com/yuin/goldmark/text"
)

var localeMarkdownPattern = regexp.MustCompile(`\.([a-z]{2}-[A-Z]{2})\.md$`)

func isMarkdownIndexFile(rel string) bool {
	base := strings.ToLower(filepath.Base(filepath.ToSlash(rel)))
	if base == "_index.md" {
		return true
	}
	return strings.HasPrefix(base, "_index.") && strings.HasSuffix(base, ".md")
}

func markdownLocale(name string) string {
	matches := localeMarkdownPattern.FindStringSubmatch(name)
	if len(matches) == 2 {
		return matches[1]
	}
	return ""
}

func indexFilenameForLocale(locale string) string {
	if locale == "" {
		return "_index.md"
	}
	return "_index." + locale + ".md"
}

func isMarkdownFile(name string) bool {
	return strings.EqualFold(filepath.Ext(name), ".md")
}

func collectTopLevelBlocks(root ast.Node) []ast.Node {
	var blocks []ast.Node
	for child := root.FirstChild(); child != nil; child = child.NextSibling() {
		blocks = append(blocks, child)
	}
	return blocks
}

func extractInlinePlainText(node ast.Node, source []byte) string {
	var builder strings.Builder
	_ = ast.Walk(node, func(current ast.Node, entering bool) (ast.WalkStatus, error) {
		if !entering {
			return ast.WalkContinue, nil
		}
		switch typed := current.(type) {
		case *ast.Text:
			builder.Write(typed.Segment.Value(source))
			if typed.SoftLineBreak() || typed.HardLineBreak() {
				builder.WriteByte('\n')
			}
		case *ast.String:
			builder.Write(typed.Value)
		case *ast.CodeSpan:
			builder.WriteString("code")
			return ast.WalkSkipChildren, nil
		}
		return ast.WalkContinue, nil
	})
	return builder.String()
}

func hasMultipleSentences(value string) bool {
	runes := []rune(strings.TrimSpace(value))
	for i := 0; i < len(runes)-1; i++ {
		switch runes[i] {
		case '.', '!', '?':
			if unicode.IsSpace(runes[i+1]) {
				return true
			}
		}
	}
	return false
}

func validateTitleBlock(rel string, block ast.Node, source []byte) []string {
	heading, ok := block.(*ast.Heading)
	if !ok || heading.Level != 1 {
		return []string{fmt.Sprintf("%s: block 1 must be a level-1 heading (# Title)", rel)}
	}
	if heading.Lines().Len() != 1 {
		return []string{fmt.Sprintf("%s: title heading must be a single line", rel)}
	}
	if strings.TrimSpace(extractInlinePlainText(heading, source)) == "" {
		return []string{fmt.Sprintf("%s: title heading must not be empty", rel)}
	}
	return nil
}

func validateLanguageBlock(rel string, block ast.Node, source []byte) []string {
	para, ok := block.(*ast.Paragraph)
	if !ok {
		return []string{fmt.Sprintf("%s: block 2 must be a language switcher paragraph", rel)}
	}
	if para.Lines().Len() != 1 {
		return []string{fmt.Sprintf("%s: language switcher must be a single line", rel)}
	}

	var children []ast.Node
	for child := para.FirstChild(); child != nil; child = child.NextSibling() {
		children = append(children, child)
	}
	if len(children) < 3 || len(children)%2 == 0 {
		return []string{fmt.Sprintf("%s: language switcher must contain at least two links separated by \" / \"", rel)}
	}

	base := filepath.Base(filepath.ToSlash(rel))
	seen := map[string]bool{}
	hasSelf := false
	var failures []string

	for i, child := range children {
		if i%2 == 0 {
			link, ok := child.(*ast.Link)
			if !ok {
				failures = append(failures, fmt.Sprintf("%s: language switcher must contain only links separated by \" / \"", rel))
				return failures
			}
			dest := string(link.Destination)
			if strings.Contains(dest, "/") || strings.Contains(dest, "#") || !isMarkdownIndexFile(dest) {
				failures = append(failures, fmt.Sprintf("%s: language switcher link %q must target a sibling _index*.md file", rel, dest))
			}
			if strings.TrimSpace(extractInlinePlainText(link, source)) == "" {
				failures = append(failures, fmt.Sprintf("%s: language switcher link %q must have non-empty label", rel, dest))
			}
			if seen[dest] {
				failures = append(failures, fmt.Sprintf("%s: duplicate language switcher link %q", rel, dest))
			}
			seen[dest] = true
			if dest == base {
				hasSelf = true
			}
		} else {
			sep, ok := child.(*ast.Text)
			if !ok || string(sep.Segment.Value(source)) != " / " {
				failures = append(failures, fmt.Sprintf("%s: language switcher links must be separated by \" / \"", rel))
				return failures
			}
		}
	}

	if !hasSelf {
		failures = append(failures, fmt.Sprintf("%s: language switcher must include a link to %s", rel, base))
	}
	return failures
}

func validateDescriptionBlock(rel string, block ast.Node, source []byte) []string {
	para, ok := block.(*ast.Paragraph)
	if !ok {
		return []string{fmt.Sprintf("%s: block 3 must be a one-line description paragraph", rel)}
	}
	if para.Lines().Len() != 1 {
		return []string{fmt.Sprintf("%s: description must be a single line", rel)}
	}

	hasDisallowedInline := false
	_ = ast.Walk(para, func(node ast.Node, entering bool) (ast.WalkStatus, error) {
		if !entering {
			return ast.WalkContinue, nil
		}
		switch node.(type) {
		case *ast.Link, *ast.AutoLink, *ast.Image:
			hasDisallowedInline = true
			return ast.WalkStop, nil
		}
		return ast.WalkContinue, nil
	})
	if hasDisallowedInline {
		return []string{fmt.Sprintf("%s: one-line description must not contain links or images", rel)}
	}

	plain := strings.TrimSpace(extractInlinePlainText(para, source))
	if plain == "" {
		return []string{fmt.Sprintf("%s: description must not be empty", rel)}
	}
	if hasMultipleSentences(plain) {
		return []string{fmt.Sprintf("%s: description must be a single sentence", rel)}
	}
	return nil
}

func validateFeatureListBlock(rel string, block ast.Node, source []byte, expectedTargets []string) []string {
	list, ok := block.(*ast.List)
	if !ok || list.IsOrdered() {
		return []string{fmt.Sprintf("%s: block 4 must be an unordered bullet list of feature links", rel)}
	}

	base := filepath.Base(filepath.ToSlash(rel))
	locale := markdownLocale(base)
	seen := map[string]bool{}
	var failures []string
	itemCount := 0

	for itemNode := list.FirstChild(); itemNode != nil; itemNode = itemNode.NextSibling() {
		item, ok := itemNode.(*ast.ListItem)
		if !ok {
			continue
		}
		itemCount++

		if item.ChildCount() != 1 {
			failures = append(failures, fmt.Sprintf("%s: list item %d must contain only a single link", rel, itemCount))
			continue
		}
		content := item.FirstChild()
		var lineCount int
		switch typed := content.(type) {
		case *ast.TextBlock:
			lineCount = typed.Lines().Len()
		case *ast.Paragraph:
			lineCount = typed.Lines().Len()
		default:
			failures = append(failures, fmt.Sprintf("%s: list item %d must contain only a single link", rel, itemCount))
			continue
		}
		if lineCount != 1 || content.ChildCount() != 1 {
			failures = append(failures, fmt.Sprintf("%s: list item %d must be a single-line link without extra text", rel, itemCount))
			continue
		}
		link, ok := content.FirstChild().(*ast.Link)
		if !ok {
			failures = append(failures, fmt.Sprintf("%s: list item %d must be a Markdown link", rel, itemCount))
			continue
		}
		if strings.TrimSpace(extractInlinePlainText(link, source)) == "" {
			failures = append(failures, fmt.Sprintf("%s: list item %d link must have non-empty label", rel, itemCount))
		}

		dest := string(link.Destination)
		parsed, err := url.Parse(dest)
		if err != nil || parsed.Scheme != "" || parsed.Host != "" {
			failures = append(failures, fmt.Sprintf("%s: list item %d link %q must be a relative Markdown path", rel, itemCount, dest))
			continue
		}
		if parsed.Fragment != "" {
			failures = append(failures, fmt.Sprintf("%s: list item %d link %q must target a separate Markdown file without a #fragment", rel, itemCount, dest))
			continue
		}
		cleanDest := filepath.ToSlash(filepath.Clean(parsed.Path))
		if !isMarkdownFile(cleanDest) {
			failures = append(failures, fmt.Sprintf("%s: list item %d link %q must target a .md file", rel, itemCount, dest))
			continue
		}
		if cleanDest == base {
			failures = append(failures, fmt.Sprintf("%s: list item %d must not link to itself (%q)", rel, itemCount, dest))
			continue
		}
		if markdownLocale(filepath.Base(cleanDest)) != locale {
			failures = append(failures, fmt.Sprintf("%s: list item %d link %q does not match index locale", rel, itemCount, dest))
		}
		if seen[cleanDest] {
			failures = append(failures, fmt.Sprintf("%s: duplicate feature link %q", rel, cleanDest))
		}
		seen[cleanDest] = true
	}

	if itemCount == 0 {
		failures = append(failures, fmt.Sprintf("%s: feature link list must not be empty", rel))
		return failures
	}

	for _, target := range expectedTargets {
		if !seen[target] {
			failures = append(failures, fmt.Sprintf("%s: missing link to %s", rel, target))
		}
	}

	return failures
}

func validateMarkdownIndexContent(rel string, source []byte, expectedTargets []string) []string {
	md := goldmark.New(goldmark.WithExtensions(extension.GFM))
	doc := md.Parser().Parse(text.NewReader(source))
	blocks := collectTopLevelBlocks(doc)

	var failures []string
	if len(blocks) != 4 {
		failures = append(failures, fmt.Sprintf("%s: index file must contain exactly 4 blocks (H1 title, language switcher, one-line description, bullet link list); found %d", rel, len(blocks)))
	}
	if len(blocks) >= 1 {
		failures = append(failures, validateTitleBlock(rel, blocks[0], source)...)
	}
	if len(blocks) >= 2 {
		failures = append(failures, validateLanguageBlock(rel, blocks[1], source)...)
	}
	if len(blocks) >= 3 {
		failures = append(failures, validateDescriptionBlock(rel, blocks[2], source)...)
	}
	if len(blocks) >= 4 {
		failures = append(failures, validateFeatureListBlock(rel, blocks[3], source, expectedTargets)...)
	}
	return failures
}

func expectedIndexTargets(indexRel string, allFiles map[string]bool) []string {
	dir := filepath.ToSlash(filepath.Dir(indexRel))
	base := filepath.Base(filepath.ToSlash(indexRel))
	locale := markdownLocale(base)
	childIndexName := indexFilenameForLocale(locale)

	var targets []string
	for rel := range allFiles {
		if rel == indexRel {
			continue
		}
		relDir := filepath.ToSlash(filepath.Dir(rel))
		relBase := filepath.Base(rel)

		if relDir == dir {
			if isMarkdownFile(relBase) && !isMarkdownIndexFile(relBase) && markdownLocale(relBase) == locale {
				targets = append(targets, relBase)
			}
			continue
		}

		parentOfRelDir := filepath.ToSlash(filepath.Dir(relDir))
		if parentOfRelDir == dir && relBase == childIndexName {
			subdir := filepath.Base(relDir)
			targets = append(targets, subdir+"/"+relBase)
		}
	}
	slices.Sort(targets)
	return targets
}

func checkMarkdownIndex(root string) error {
	command := exec.Command("git", "ls-files", "--cached", "--others", "--exclude-standard", "-z")
	command.Dir = root
	output, err := command.Output()
	if err != nil {
		return fmt.Errorf("failed to list files for Markdown index validation: %w", err)
	}

	allFiles := map[string]bool{}
	var indexFiles []string
	for _, name := range strings.Split(string(output), "\x00") {
		if name == "" {
			continue
		}
		rel := filepath.ToSlash(name)
		path := filepath.Join(root, filepath.FromSlash(rel))
		info, err := os.Stat(path)
		if os.IsNotExist(err) {
			continue
		}
		if err != nil {
			return err
		}
		if !info.Mode().IsRegular() {
			continue
		}
		allFiles[rel] = true
		if isMarkdownIndexFile(rel) {
			indexFiles = append(indexFiles, rel)
		}
	}
	slices.Sort(indexFiles)

	var failures []string
	for _, rel := range indexFiles {
		path := filepath.Join(root, filepath.FromSlash(rel))
		content, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		expected := expectedIndexTargets(rel, allFiles)
		failures = append(failures, validateMarkdownIndexContent(rel, content, expected)...)
	}

	if len(failures) > 0 {
		slices.Sort(failures)
		return fmt.Errorf("Markdown index validation failed\n%s", strings.Join(failures, "\n"))
	}
	return nil
}
