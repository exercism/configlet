// Package format writes a track's JSON config files in their canonical form.
package format

import (
	"fmt"
	"os"
	"path/filepath"
	"strconv"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/sync"
	"github.com/exercism/configlet/internal/ui"
)

type document struct {
	path   string
	format func() string
}

// configPaths returns the config files to format, and how to format each.
// It skips the track config.json when formatting a single exercise.
func configPaths(conf *cli.Conf, slugs sync.Slugs) []document {
	var docs []document
	add := func(path string, format func() string) {
		docs = append(docs, document{path, format})
	}
	if conf.Exercise == "" {
		path := paths.Join(conf.TrackDir, "config.json")
		add(path, func() string {
			data, _ := os.ReadFile(path)
			t := config.ParseTrackConfig(string(data))
			return t.Pretty()
		})
	}
	exercisesDir := paths.Join(conf.TrackDir, "exercises")
	for _, kind := range []string{"concept", "practice"} {
		list := slugs.Concept
		if kind == "practice" {
			list = slugs.Practice
		}
		for _, slug := range list {
			kindDir := paths.Join(exercisesDir, kind)
			metaPath := paths.Child(kindDir, slug, ".meta", "config.json")
			add(metaPath, func() string {
				e := config.ReadExerciseConfig(kind, metaPath)
				return e.Pretty(config.Fmt)
			})
			if p := paths.Child(kindDir, slug, ".approaches", "config.json"); paths.FileExists(p) {
				add(p, func() string {
					var c config.ApproachesConfig
					config.ReadFile(p, &c, "")
					return c.Pretty()
				})
			}
			if p := paths.Child(kindDir, slug, ".articles", "config.json"); paths.FileExists(p) {
				add(p, func() string {
					var c config.ArticlesConfig
					config.ReadFile(p, &c, "")
					return c.Pretty()
				})
			}
		}
	}
	return docs
}

// Fmt runs `configlet fmt`.
func Fmt(conf *cli.Conf) {
	trackConfigPath := paths.Join(conf.TrackDir, "config.json")
	track := config.ReadTrackConfig(trackConfigPath)
	ui.LogNormal(fmt.Sprintf("Found %d Concept Exercises and %d Practice Exercises in %s",
		len(track.Exercises.Concept), len(track.Exercises.Practice), trackConfigPath))
	slugs := sync.GetSlugs(&track, conf.Exercise, trackConfigPath)
	ui.LogNormal("Looking for exercises that lack a formatted '.meta/config.json', " +
		"'.approaches/config.json'\nor '.articles/config.json' file...")

	type formatted struct{ path, contents string }
	var unformatted []formatted
	for _, doc := range configPaths(conf, slugs) {
		contents := doc.format()
		rel := paths.Rel(doc.path, conf.TrackDir)
		if current, err := os.ReadFile(doc.path); err == nil && string(current) == contents {
			ui.LogDetailed("Already formatted: " + rel)
			continue
		}
		if len(unformatted) == 0 {
			ui.LogNormal("The below paths are relative to '" + conf.TrackDir + "'")
		}
		ui.LogNormal("Not formatted: " + rel)
		unformatted = append(unformatted, formatted{doc.path, contents})
	}

	if len(unformatted) == 0 {
		wording := "Every"
		if conf.Exercise != "" {
			wording = "The `" + conf.Exercise + "`"
		}
		ui.LogNormal(wording + " exercise config is already formatted!")
		ui.Exit(0)
	}
	s := "s"
	if conf.Exercise != "" {
		s = ""
	}
	if !conf.Update || !(conf.Yes || ui.Confirm("Format the above file"+s)) {
		ui.Exit(1)
	}
	for _, doc := range unformatted {
		ui.LogDetailed("Writing formatted: " + doc.path)
		if err := os.MkdirAll(filepath.Dir(doc.path), 0o755); err != nil {
			ui.Error(err.Error())
		}
		if err := os.WriteFile(doc.path, []byte(doc.contents), 0o644); err != nil {
			ui.Error(err.Error())
		}
	}
	n := len(unformatted)
	plural := ""
	if n > 1 {
		plural = "s"
	}
	ui.LogNormal("Formatted " + strconv.Itoa(n) + " file" + plural)
}
