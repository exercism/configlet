// Package create adds exercises, approaches and articles to a track.
package create

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"unicode"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/probspecs"
	"github.com/exercism/configlet/internal/sync"
	"github.com/exercism/configlet/internal/ui"
	"github.com/exercism/configlet/internal/uuid"
)

// Create runs `configlet create`.
func Create(conf *cli.Conf) {
	switch {
	case conf.Approach != "":
		if conf.Exercise == "" {
			ui.Fatal("Please specify an exercise to create an approach for, using --exercise <slug>")
		}
		if conf.Article != "" {
			ui.Fatal("Both --approach and --article were provided. Please specify only one.")
		}
		if conf.Difficulty != 0 {
			ui.Fatal("The difficulty argument is not supported for approaches")
		}
		createDoc(conf, ".approaches", conf.Approach)
	case conf.Article != "":
		if conf.Exercise == "" {
			ui.Fatal("Please specify an exercise to create an article for, using --exercise <slug>")
		}
		if conf.Difficulty != 0 {
			ui.Fatal("The difficulty argument is not supported for articles")
		}
		createDoc(conf, ".articles", conf.Article)
	case conf.ConceptExercise != "":
		if conf.Difficulty != 0 {
			ui.Fatal("The difficulty argument is not supported for concept exercises")
		}
		createExercise(conf, "concept", conf.ConceptExercise)
	case conf.PracticeExercise != "":
		createExercise(conf, "practice", conf.PracticeExercise)
	default:
		ui.Fatal("Please specify `--practice-exercise <slug>`, `--concept-exercise <slug>`, " +
			"`--article <slug>` or `--approach <slug>`")
	}
}

// titleCase turns "two-fer" into "Two Fer".
func titleCase(slug string) string {
	words := strings.Split(slug, "-")
	for i, w := range words {
		if w != "" {
			words[i] = strings.ToUpper(w[:1]) + w[1:]
		}
	}
	return strings.Join(words, " ")
}

func mustWrite(path, contents string) {
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		ui.Error(err.Error())
	}
	if err := os.WriteFile(path, []byte(contents), 0o644); err != nil {
		ui.Error(err.Error())
	}
}

// createDoc creates an approach (docDir ".approaches") or an article
// (docDir ".articles") for the exercise given with --exercise.
func createDoc(conf *cli.Conf, docDir, slug string) {
	trackConfigPath := paths.Join(conf.TrackDir, "config.json")
	track := config.ReadTrackConfig(trackConfigPath)
	slugs := sync.GetSlugs(&track, "", trackConfigPath)
	var exerciseDir string
	switch {
	case slices.Contains(slugs.Concept, conf.Exercise):
		exerciseDir = paths.Join(conf.TrackDir, "exercises", "concept", conf.Exercise)
	case slices.Contains(slugs.Practice, conf.Exercise):
		exerciseDir = paths.Join(conf.TrackDir, "exercises", "practice", conf.Exercise)
	default:
		ui.Fatal(fmt.Sprintf("The `-e, --exercise` option was used to specify an exercise slug, "+
			"but `%s` is not an slug in the track config:\n%s", conf.Exercise, trackConfigPath))
	}

	dir := paths.Join(exerciseDir, docDir)
	configPath := paths.Join(dir, "config.json")
	title := titleCase(slug)
	var contents string
	kind, snippet := "approach", "snippet.txt"
	if docDir == ".approaches" {
		var c config.ApproachesConfig
		if paths.FileExists(configPath) {
			config.ReadFile(configPath, &c)
		}
		if !slices.ContainsFunc(c.Approaches, func(a config.Approach) bool { return a.Slug == slug }) {
			c.Approaches = append(c.Approaches, config.Approach{UUID: uuid.New(), Slug: slug, Title: title, Authors: []string{}})
			contents = c.Pretty()
		}
	} else {
		kind, snippet = "article", "snippet.md"
		var c config.ArticlesConfig
		if paths.FileExists(configPath) {
			config.ReadFile(configPath, &c)
		}
		if !slices.ContainsFunc(c.Articles, func(a config.Article) bool { return a.Slug == slug }) {
			c.Articles = append(c.Articles, config.Article{UUID: uuid.New(), Slug: slug, Title: title, Authors: []string{}})
			contents = c.Pretty()
		}
	}
	if contents != "" {
		mustWrite(configPath, contents)
	}
	if p := paths.Join(dir, slug, "content.md"); !paths.FileExists(p) {
		mustWrite(p, "# "+title+"\n\n")
	}
	if p := paths.Join(dir, slug, snippet); !paths.FileExists(p) {
		mustWrite(p, "")
	}
	ui.Echo(fmt.Sprintf("Created %s '%s' for the exercise '%s'.", kind, slug, conf.Exercise))
}

// unicodeTitle capitalizes the first letter of each space-separated word.
func unicodeTitle(s string) string {
	runes := []rune(s)
	for i, r := range runes {
		if i == 0 || unicode.IsSpace(runes[i-1]) {
			runes[i] = unicode.ToTitle(r)
		}
	}
	return string(runes)
}

// createExercise adds a Concept or Practice Exercise to the track config, and
// creates its files.
func createExercise(conf *cli.Conf, kind, slug string) {
	trackConfigPath := paths.Join(conf.TrackDir, "config.json")
	track := config.ReadTrackConfig(trackConfigPath)
	slugs := sync.GetSlugs(&track, "", trackConfigPath)
	for _, existing := range []struct {
		kind  string
		slugs []string
	}{
		{"concept", slugs.Concept}, {"practice", slugs.Practice}} {
		if slices.Contains(existing.slugs, slug) {
			ui.Fatal(fmt.Sprintf("There already is a %s exercise with `%s` as the slug in the track config:\n%s",
				existing.kind, slug, trackConfigPath))
		}
	}

	probSpecsDir := probspecs.Dir(conf.Offline)
	if kind == "concept" {
		if paths.DirExists(paths.Join(probSpecsDir, "exercises", slug)) {
			ui.Fatal(fmt.Sprintf("There already is an exercise with `%s` as the slug in the problem specifications repo", slug))
		}
		track.Exercises.Concept = append(track.Exercises.Concept, config.ConceptExercise{
			Slug: slug, Name: unicodeTitle(strings.ReplaceAll(slug, "-", " ")), UUID: uuid.New(),
			Concepts: config.StringSet{}, Prerequisites: config.StringSet{}})
	} else {
		name := slug
		if p := paths.Join(probSpecsDir, "exercises", slug, "metadata.toml"); paths.FileExists(p) {
			name = sync.ReadMetadata(p).Title
		}
		difficulty := conf.Difficulty
		if difficulty == 0 {
			difficulty = 1
		}
		track.Exercises.Practice = append(track.Exercises.Practice, config.PracticeExercise{
			Slug: slug, Name: name, UUID: uuid.New(), Difficulty: difficulty,
			Practices: config.StringSet{}, Prerequisites: config.StringSet{}})
	}
	mustWrite(trackConfigPath, track.Pretty())

	exerciseDir := paths.Join(conf.TrackDir, "exercises", kind, slug)
	if kind == "concept" {
		mustWrite(paths.Join(exerciseDir, ".docs", "introduction.md"), "")
	}
	mustWrite(paths.Join(exerciseDir, ".docs", "instructions.md"), "")

	level := ui.Level
	ui.Level = ui.Quiet
	syncConf := cli.Conf{Command: cli.Sync, TrackDir: conf.TrackDir, Verbosity: ui.Normal,
		Exercise: slug, Offline: conf.Offline, Update: true, Yes: true,
		Scope: cli.AllScopes, TestsMode: "include"}
	sync.Run(&syncConf)

	patterns := track.Files
	example := patterns.Example
	if kind == "concept" {
		example = patterns.Exemplar
	}
	for _, list := range [][]string{patterns.Solution, patterns.Test, patterns.Editor, patterns.Invalidator, example} {
		for _, p := range sync.Filepaths(list, slug) {
			mustWrite(paths.Join(exerciseDir, p), "")
		}
	}
	if conf.Author != "" {
		path := paths.Join(exerciseDir, ".meta", "config.json")
		e := config.ReadExerciseConfig(kind, path)
		e.Authors = append(e.Authors, conf.Author)
		mustWrite(path, e.Pretty(config.Fmt))
	}
	ui.Level = level

	ui.LogNormal(fmt.Sprintf("Created %s exercise '%s'.", kind, slug))
}
