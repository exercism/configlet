// Package generate writes Concept Exercise introduction.md files from their
// introduction.md.tpl templates.
package generate

import (
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

const whitespace = " \t\v\r\n\f"

func startsWith(s string, i int, prefix string) bool {
	return i <= len(s) && strings.HasPrefix(s[i:], prefix)
}

// AlterHeadings returns a concept's introduction, ready to include in an
// exercise introduction. It removes the top-level heading and adds h2 (when
// given) as a level-2 heading. It demotes the other headings, except in code
// blocks and HTML comments. It moves link reference definitions to linkDefs.
func AlterHeadings(s string, linkDefs *[]string, h2 string) string {
	var b strings.Builder
	i := len(s) - len(strings.TrimLeft(s, whitespace))
	if startsWith(s, i, "# ") {
		if j := strings.IndexByte(s[i:], '\n'); j >= 0 {
			i += j
		} else {
			i = len(s)
		}
	}
	if h2 != "" {
		b.WriteString("## " + h2)
	}
	inFence, inTildeFence, inComment := false, false, false
	for ; i < len(s); i++ {
		b.WriteByte(s[i])
		if s[i] == '\n' {
			inBlock := inFence || inTildeFence || inComment
			switch {
			case startsWith(s, i+1, "#") && !inBlock:
				b.WriteByte('#')
			case startsWith(s, i+1, "[") && !inBlock:
				j := index(s, "]:", i+2)
				if j > i+2 && j < index(s, "\n", i+2) {
					end := index(s, "\n", i+1)
					if end < 0 {
						end = len(s)
					}
					line := s[i+1 : end]
					if !slices.Contains(*linkDefs, line) {
						*linkDefs = append(*linkDefs, line)
					}
					i = end - 1
				}
			case startsWith(s, i+1, "```"):
				inFence = !inFence
			case startsWith(s, i+1, "~~~"):
				inTildeFence = !inTildeFence
			case startsWith(s, i+1, "<!--"):
				inComment = true
			}
		} else if inComment && startsWith(s, i, "-->") {
			inComment = false
		}
	}
	return strings.Trim(b.String(), whitespace)
}

// index returns the index of sub in s at or after start, or -1.
func index(s, sub string, start int) int {
	if start > len(s) {
		return -1
	}
	if j := strings.Index(s[start:], sub); j >= 0 {
		return start + j
	}
	return -1
}

func conceptIntroduction(trackDir, slug, templatePath string, linkDefs *[]string, h2 string) string {
	dir := paths.Join(trackDir, "concepts", slug)
	if !paths.DirExists(dir) {
		ui.ErrorLine("Directory "+dir+" not found for concept '"+slug+"'", templatePath)
		ui.Exit(1)
	}
	path := paths.Join(dir, "introduction.md")
	data, err := os.ReadFile(path)
	if err != nil {
		ui.ErrorLine("File "+path+" not found for concept '"+slug+"'", templatePath)
		ui.Exit(1)
	}
	return AlterHeadings(string(data), linkDefs, h2)
}

// placeholder matches a placeholder such as "%{concept: some-slug}" at s[*i].
// Like earlier configlet versions, it moves *i past the part that matched,
// even when the whole placeholder doesn't match.
func placeholder(s string, i *int) (string, bool) {
	lit := func(l string) bool {
		if startsWith(s, *i, l) {
			*i += len(l)
			return true
		}
		return false
	}
	spaces := func() {
		for *i < len(s) && s[*i] == ' ' {
			*i++
		}
	}
	if !lit("%{") {
		return "", false
	}
	spaces()
	if !lit("concept") {
		return "", false
	}
	spaces()
	if !lit(":") {
		return "", false
	}
	spaces()
	start := *i
	for *i < len(s) && (s[*i] >= 'a' && s[*i] <= 'z' || s[*i] >= '0' && s[*i] <= '9' || s[*i] == '-') {
		*i++
	}
	slug := s[start:*i]
	if slug == "" {
		return "", false
	}
	spaces()
	return slug, lit("}")
}

// Introduction returns the introduction.md generated from the template at
// templatePath. names maps each concept slug to its name.
func Introduction(trackDir, templatePath string, names map[string]string) string {
	data, _ := os.ReadFile(templatePath)
	content := string(data)
	var b strings.Builder
	var linkDefs []string
	headingLevel := 1
	for i := 0; i < len(content); {
		if slug, ok := placeholder(content, &i); ok {
			if slug[0] == '-' || slug[len(slug)-1] == '-' || strings.Contains(slug, "--") {
				ui.ErrorLine("Concept '"+slug+"' is invalid. A slug cannot start or end with a '-', "+
					"or contain consecutive '-' characters", templatePath)
			}
			name, ok := names[slug]
			if !ok {
				ui.ErrorLine("Concept '"+slug+"' does not exist in track config.json", templatePath)
				ui.Exit(1)
			}
			h2 := name
			if headingLevel == 2 {
				h2 = ""
			}
			b.WriteString(conceptIntroduction(trackDir, slug, templatePath, &linkDefs, h2))
			continue
		}
		if i >= len(content) {
			break
		}
		if startsWith(content, i, "\n#") {
			headingLevel = len(content[i+1:]) - len(strings.TrimLeft(content[i+1:], "#"))
		}
		b.WriteByte(content[i])
		i++
	}
	result := strings.Trim(b.String(), whitespace) + "\n"
	if len(linkDefs) > 0 {
		result += "\n" + strings.Join(linkDefs, "\n") + "\n"
	}
	return result
}

// Generate runs `configlet generate`.
func Generate(conf *cli.Conf) {
	trackConfigPath := paths.Join(conf.TrackDir, "config.json")
	data, err := os.ReadFile(trackConfigPath)
	if err != nil {
		ui.Error("cannot open: " + trackConfigPath)
	}
	track := config.ParseTrackConfig(string(data))
	names := map[string]string{}
	for _, c := range track.Concepts {
		names[c.Slug] = c.Name
	}

	type generated struct{ path, contents string }
	var outdated []generated
	for _, dir := range paths.Subdirs(paths.Join(conf.TrackDir, "exercises", "concept")) {
		if conf.Exercise != "" && conf.Exercise != filepath.Base(dir) {
			continue
		}
		tpl := paths.Join(dir, ".docs", "introduction.md.tpl")
		if !paths.FileExists(tpl) {
			continue
		}
		contents := Introduction(conf.TrackDir, tpl, names)
		path := strings.TrimSuffix(tpl, ".tpl")
		rel := paths.Rel(path, conf.TrackDir)
		current, err := os.ReadFile(path)
		switch {
		case err != nil:
			ui.LogNormal("Missing: " + rel)
		case string(current) == contents:
			ui.LogDetailed("Up-to-date: " + rel)
			continue
		default:
			ui.LogNormal("Outdated: " + rel)
		}
		outdated = append(outdated, generated{path, contents})
	}

	if len(outdated) == 0 {
		wording := "Every"
		if conf.Exercise != "" {
			wording = "The `" + conf.Exercise + "`"
		}
		ui.LogNormal(wording + " introduction file is up-to-date!")
		ui.Exit(0)
	}
	s := "s"
	if conf.Exercise != "" {
		s = ""
	}
	if !conf.Update || !(conf.Yes || ui.Confirm("Generate (update) the above file"+s)) {
		ui.Exit(1)
	}
	for _, g := range outdated {
		ui.LogDetailed("Generating: " + g.path)
		if err := os.WriteFile(g.path, []byte(g.contents), 0o644); err != nil {
			ui.Error(err.Error())
		}
	}
	plural := ""
	if len(outdated) > 1 {
		plural = "s"
	}
	ui.LogNormal("Generated " + strconv.Itoa(len(outdated)) + " file" + plural)
}
