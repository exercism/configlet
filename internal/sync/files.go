package sync

import (
	"slices"
	"strconv"
	"strings"

	"github.com/BurntSushi/toml"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

// Filepaths replaces the placeholders in patterns with forms of slug. For
// example, "%{snake_slug}.py" becomes "two_fer.py" for "two-fer".
func Filepaths(patterns []string, slug string) []string {
	camel := func(upperFirst bool) string {
		var b strings.Builder
		upper := upperFirst
		for _, c := range slug {
			if c == '-' {
				upper = true
				continue
			}
			if upper {
				c = []rune(strings.ToUpper(string(c)))[0]
			}
			b.WriteRune(c)
			upper = false
		}
		return b.String()
	}
	r := strings.NewReplacer("%{snake_slug}", strings.ReplaceAll(slug, "-", "_"),
		"%{kebab_slug}", slug, "%{camel_slug}", camel(false), "%{pascal_slug}", camel(true))
	result := make([]string, len(patterns))
	for i, p := range patterns {
		result[i] = r.Replace(p)
	}
	return result
}

// fillFiles sets each empty list in f from the track's patterns.
func fillFiles(f *config.ExerciseFiles, kind string, patterns *config.FilePatterns, slug string) {
	fill := func(list *[]string, patterns []string) {
		if isEmpty(*list) && len(patterns) > 0 {
			*list = Filepaths(patterns, slug)
		}
	}
	fill(&f.Solution, patterns.Solution)
	fill(&f.Test, patterns.Test)
	fill(&f.Editor, patterns.Editor)
	fill(&f.Invalidator, patterns.Invalidator)
	if kind == "concept" {
		fill(&f.Exemplar, patterns.Exemplar)
	} else {
		fill(&f.Example, patterns.Example)
	}
}

func isEmpty(list []string) bool { return len(list) == 0 || len(list) == 1 && list[0] == "" }

// filesSynced reports whether every list in f is filled, or has no pattern
// to fill it from.
func filesSynced(f *config.ExerciseFiles, kind string, p *config.FilePatterns) bool {
	ok := func(list, patterns []string) bool { return len(patterns) == 0 || !isEmpty(list) }
	unique := ok(f.Example, p.Example)
	if kind == "concept" {
		unique = ok(f.Exemplar, p.Exemplar)
	}
	return unique && ok(f.Solution, p.Solution) && ok(f.Test, p.Test) &&
		ok(f.Editor, p.Editor) && ok(f.Invalidator, p.Invalidator)
}

// filepaths checks that each exercise's .meta/config.json has its `files`
// filled in, and fills them from the track's patterns if asked.
func (s *syncer) filepaths(slugs Slugs, patterns *config.FilePatterns, practiceDir, conceptDir string) {
	var toWrite []file
	for _, kind := range []string{"concept", "practice"} {
		dir, list := conceptDir, slugs.Concept
		if kind == "practice" {
			dir, list = practiceDir, slugs.Practice
		}
		for _, slug := range list {
			path := paths.Child(dir, slug, ".meta", "config.json")
			if paths.FileExists(path) {
				e := config.ReadExerciseConfig(kind, path)
				if filesSynced(&e.Files, kind, patterns) {
					ui.LogDetailed("[skip] filepaths: up-to-date: " + slug)
					continue
				}
				ui.LogNormal("[warn] filepaths: unsynced: " + s.padding() + slug)
				s.markUnsynced(cli.Filepaths)
				fillFiles(&e.Files, kind, patterns, slug)
				toWrite = append(toWrite, file{path, e.Pretty(config.Sync)})
				continue
			}
			if paths.DirExists(parentDir(path)) {
				ui.LogNormal("[warn] filepaths: missing .meta/config.json: " + slug)
			} else {
				ui.LogNormal("[warn] filepaths: missing .meta directory: " + slug)
			}
			s.markUnsynced(cli.Filepaths)
			if s.conf.Update {
				e := config.ExerciseConfig{Kind: kind}
				fillFiles(&e.Files, kind, patterns, slug)
				toWrite = append(toWrite, file{path, e.Pretty(config.Sync)})
			}
		}
	}

	if s.conf.Update && len(toWrite) > 0 && s.confirm(cli.Filepaths) {
		writeFiles(toWrite, ".meta/config.json")
		ui.LogNormal("Updated the filepaths for " + strconv.Itoa(len(toWrite)) + " exercise" + plural(len(toWrite)))
		s.markSynced(cli.Filepaths)
	}
}

// Metadata holds the values in a problem-specifications metadata.toml file.
type Metadata struct {
	Title     string
	Blurb     string
	Source    *string
	SourceURL *string
}

// ReadMetadata parses the metadata.toml file at path.
func ReadMetadata(path string) Metadata {
	var raw map[string]any
	if _, err := toml.DecodeFile(path, &raw); err != nil {
		ui.Error(err.Error())
	}
	str := func(k string) *string {
		v, ok := raw[k]
		if !ok {
			return nil
		}
		s, _ := v.(string)
		return &s
	}
	m := Metadata{Source: str("source"), SourceURL: str("source_url")}
	if t := str("title"); t != nil {
		m.Title = *t
	}
	if b := str("blurb"); b != nil {
		m.Blurb = *b
	}
	return m
}

func equalPtr(a, b *string) bool { return a == nil && b == nil || a != nil && b != nil && *a == *b }

// metadataUpToDate reports whether e has the blurb, source and source_url in m.
func metadataUpToDate(e *config.ExerciseConfig, m Metadata) bool {
	return e.Blurb == m.Blurb && equalPtr(e.Source, m.Source) && equalPtr(e.SourceURL, m.SourceURL)
}

// SetMetadata copies the metadata into e, adding any new keys at the end.
func SetMetadata(e *config.ExerciseConfig, m Metadata) {
	e.Blurb, e.Source, e.SourceURL = m.Blurb, m.Source, m.SourceURL
	for _, kv := range []struct {
		key string
		set bool
	}{{"blurb", m.Blurb != ""}, {"source", m.Source != nil}, {"source_url", m.SourceURL != nil}} {
		if kv.set && !slices.Contains(e.KeyOrder, kv.key) {
			e.KeyOrder = append(e.KeyOrder, kv.key)
		}
	}
}

// metadata checks that each Practice Exercise's .meta/config.json has the
// blurb, source and source_url from problem-specifications, and updates them
// if asked.
func (s *syncer) metadata(slugs []string, practiceDir, psExercisesDir string, specSlug func(string) string) {
	var toWrite []file
	for _, slug := range slugs {
		psDir := paths.Child(psExercisesDir, specSlug(slug))
		if !paths.DirExists(psDir) {
			ui.LogDetailed("[skip] metadata: exercise does not exist in problem-specifications: " + slug)
			continue
		}
		tomlPath := paths.Child(psDir, "metadata.toml")
		configPath := paths.Child(practiceDir, slug, ".meta", "config.json")
		if !paths.FileExists(tomlPath) {
			ui.LogNormal("[error] metadata: " + slug + ": missing " + tomlPath)
			continue
		}
		if paths.FileExists(configPath) {
			m := ReadMetadata(tomlPath)
			e := config.ReadExerciseConfig("practice", configPath)
			if metadataUpToDate(&e, m) {
				ui.LogDetailed("[skip] metadata: up-to-date: " + slug)
				continue
			}
			ui.LogNormal("[warn] metadata: unsynced: " + s.padding() + slug)
			s.markUnsynced(cli.Metadata)
			if s.conf.Update {
				SetMetadata(&e, m)
				toWrite = append(toWrite, file{configPath, e.Pretty(config.Sync)})
			}
			continue
		}
		if paths.DirExists(parentDir(configPath)) {
			ui.LogNormal("[warn] metadata: missing .meta/config.json file: " + slug)
		} else {
			ui.LogNormal("[warn] metadata: missing .meta directory: " + slug)
		}
		s.markUnsynced(cli.Metadata)
		if s.conf.Update {
			e := config.ExerciseConfig{Kind: "practice"}
			SetMetadata(&e, ReadMetadata(tomlPath))
			toWrite = append(toWrite, file{configPath, e.Pretty(config.Sync)})
		}
	}

	if s.conf.Update && len(toWrite) > 0 && s.confirm(cli.Metadata) {
		writeFiles(toWrite, ".meta/config.json")
		ui.LogNormal("Updated the metadata for " + strconv.Itoa(len(toWrite)) + " Practice Exercise" + plural(len(toWrite)))
		s.markSynced(cli.Metadata)
	}
}
