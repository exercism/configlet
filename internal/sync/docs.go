package sync

import (
	"os"
	"strconv"
	"strings"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

// docs checks that each Practice Exercise's .docs/instructions.md and
// .docs/introduction.md files match problem-specifications, and updates them
// if asked.
func (s *syncer) docs(slugs []string, practiceDir, psExercisesDir string, specSlug func(string) string) {
	var toWrite []file
	for _, slug := range slugs {
		psDir := paths.Child(psExercisesDir, specSlug(slug))
		if !paths.DirExists(psDir) {
			ui.LogDetailed("[skip] docs: exercise does not exist in problem-specifications: " + slug)
			continue
		}
		docsDir := paths.Child(practiceDir, slug, ".docs")
		// The track's instructions come from the upstream instructions.md, or
		// else from description.md.
		switch {
		case paths.FileExists(paths.Child(psDir, "instructions.md")):
			toWrite = s.checkDoc(toWrite, paths.Child(psDir, "instructions.md"), paths.Child(docsDir, "instructions.md"), slug, "instructions", false)
		case paths.FileExists(paths.Child(psDir, "description.md")):
			toWrite = s.checkDoc(toWrite, paths.Child(psDir, "description.md"), paths.Child(docsDir, "instructions.md"), slug, "instructions", true)
		default:
			ui.LogNormal("[error] docs: missing upstream instructions or description file: " + slug)
		}
		if paths.FileExists(paths.Child(psDir, "introduction.md")) {
			toWrite = s.checkDoc(toWrite, paths.Child(psDir, "introduction.md"), paths.Child(docsDir, "introduction.md"), slug, "introduction", false)
		}
	}

	if s.conf.Update && len(toWrite) > 0 && s.confirm(cli.Docs) {
		writeFiles(toWrite, ".docs/instructions.md", ".docs/introduction.md")
		ui.LogNormal("Updated the docs for " + strconv.Itoa(len(toWrite)) + " Practice Exercise" + plural(len(toWrite)))
		s.markSynced(cli.Docs)
	}
}

func (s *syncer) checkDoc(toWrite []file, src, dest, slug, kind string, isDescription bool) []file {
	data, err := os.ReadFile(src)
	if err != nil {
		ui.Error(err.Error())
	}
	contents := string(data)
	if isDescription {
		// Replace a starting "# Description" heading with "# Instructions".
		const desc = "# Description"
		if strings.HasPrefix(contents, desc) && len(contents) > len(desc) &&
			(contents[len(desc)] == '\n' || contents[len(desc)] == '\r') {
			contents = "# Instructions" + contents[len(desc):]
		}
	}

	switch {
	case contents == "":
		ui.LogNormal("[error] docs: empty source file: " + src)
		return toWrite
	case paths.FileExists(dest):
		current, _ := os.ReadFile(dest)
		if string(current) == contents {
			ui.LogDetailed("[skip] docs: " + kind + " up-to-date: " + slug)
			return toWrite
		}
		ui.LogNormal("[warn] docs: " + kind + " unsynced: " + s.padding() + slug)
	case paths.DirExists(parentDir(dest)):
		ui.LogNormal("[warn] docs: " + kind + " missing: " + slug)
	default:
		ui.LogNormal("[warn] docs: missing .docs directory: " + slug)
	}
	s.markUnsynced(cli.Docs)
	return append(toWrite, file{dest, contents})
}
