// Package sync checks and updates Practice Exercise docs, metadata and tests
// from problem-specifications, and exercise filepaths from the track config.
package sync

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/probspecs"
	"github.com/exercism/configlet/internal/ui"
)

const yesWithChooseMsg = `'-y, --yes' was provided to non-interactively update, but tests are in
the syncing scope and the tests updating mode is 'choose'.

You can either:
- use '--tests include' or '--tests exclude' to non-interactively include/exclude
  missing tests
- or narrow the syncing scope via some combination of '--docs', '--filepaths', and
  '--metadata' (removing '--tests' if it was passed)
- or remove '-y, --yes', and update by answering prompts

If no syncing scope option is provided, configlet uses the full syncing scope.
If '--tests' is provided without an argument, configlet uses the 'choose' mode.`

const nonInteractiveMsg = `configlet ran in a non-interactive context, but interaction was required because
'--update' was passed without '--yes', and at least one of docs, filepaths, and
metadata were in the syncing scope.

You can either:
- keep using configlet non-interactively, and add the '--yes' option to perform
  changes without confirmation
- or keep using configlet non-interactively, and remove the '--update' option so
  that configlet performs no changes
- or run the same command in an interactive terminal, to update by answering
  prompts`

// Slugs holds the slugs of a track's exercises, in alphabetical order.
// Practice holds only the exercises that are not deprecated.
type Slugs struct {
	Concept  []string
	Practice []string
}

// GetSlugs returns the exercise slugs in t. If exercise is not empty, it
// returns only that exercise, and exits with an error if the track lacks it.
func GetSlugs(t *config.TrackConfig, exercise, trackConfigPath string) Slugs {
	var s Slugs
	for _, e := range t.Exercises.Concept {
		s.Concept = append(s.Concept, e.Slug)
	}
	for _, e := range t.Exercises.Practice {
		if e.Status != config.StatusDeprecated {
			s.Practice = append(s.Practice, e.Slug)
		}
	}
	slices.Sort(s.Concept)
	slices.Sort(s.Practice)
	switch {
	case exercise == "":
	case slices.Contains(s.Concept, exercise):
		s = Slugs{Concept: []string{exercise}}
	case slices.Contains(s.Practice, exercise):
		s = Slugs{Practice: []string{exercise}}
	default:
		ui.Fatal(fmt.Sprintf("The `-e, --exercise` option was used to specify an exercise "+
			"slug, but `%s` is not an slug in the track config:\n%s", exercise, trackConfigPath))
	}
	return s
}

// syncer holds the state of one sync run.
type syncer struct {
	conf     *cli.Conf
	unsynced []string // The kinds of data that are still unsynced.
}

func (s *syncer) markUnsynced(kind string) {
	if !slices.Contains(s.unsynced, kind) {
		s.unsynced = append(s.unsynced, kind)
	}
}

func (s *syncer) markSynced(kind string) {
	s.unsynced = slices.DeleteFunc(s.unsynced, func(k string) bool { return k == kind })
}

// confirm reports whether to write the update for kind.
func (s *syncer) confirm(kind string) bool {
	return s.conf.Yes || ui.Confirm("sync the above "+kind)
}

// padding aligns slugs in the output when the verbosity is detailed.
func (s *syncer) padding() string {
	if s.conf.Verbosity == ui.Detailed {
		return "  "
	}
	return ""
}

// Run checks the data in conf.Scope, and updates them if --update was passed
// and the user confirms. It returns the kinds of data that are still unsynced.
func Run(conf *cli.Conf) []string {
	trackConfigPath := paths.Join(conf.TrackDir, "config.json")
	track := config.ReadTrackConfig(trackConfigPath)
	slugs := GetSlugs(&track, conf.Exercise, trackConfigPath)
	specSlugs := map[string]string{}
	for _, e := range track.Exercises.Practice {
		specSlugs[e.Slug] = e.SpecSlug()
	}
	specSlug := func(slug string) string {
		if s, ok := specSlugs[slug]; ok {
			return s
		}
		return slug
	}
	ui.LogDetailed(fmt.Sprintf("Found %d Concept Exercises and %d Practice Exercises in %s",
		len(slugs.Concept), len(slugs.Practice), trackConfigPath))

	probSpecsDir := "this_will_not_be_used"
	if !slices.Equal(conf.Scope, []string{cli.Filepaths}) {
		probSpecsDir = probspecs.Dir(conf.Offline)
	}
	psExercisesDir := paths.Join(probSpecsDir, "exercises")
	exercisesDir := paths.Join(conf.TrackDir, "exercises")
	practiceDir := paths.Join(exercisesDir, "practice")

	ui.LogNormal("Checking exercises...")
	s := &syncer{conf: conf}
	for _, kind := range conf.Scope {
		switch kind {
		case cli.Docs:
			s.docs(slugs.Practice, practiceDir, psExercisesDir, specSlug)
		case cli.Metadata:
			s.metadata(slugs.Practice, practiceDir, psExercisesDir, specSlug)
		case cli.Filepaths:
			s.filepaths(slugs, &track.Files, practiceDir, paths.Join(exercisesDir, "concept"))
		case cli.Tests:
			s.tests(probSpecsDir, specSlug)
		}
	}
	slices.SortFunc(s.unsynced, func(a, b string) int {
		return slices.Index(cli.AllScopes, a) - slices.Index(cli.AllScopes, b)
	})
	return s.unsynced
}

// Sync runs `configlet sync`, and exits with 1 if any data are unsynced.
func Sync(conf *cli.Conf) {
	if conf.Update {
		if conf.Yes && conf.InScope(cli.Tests) && conf.TestsMode == "choose" {
			ui.Error(yesWithChooseMsg)
		}
		if !conf.Yes && !ui.StdinIsTerminal() &&
			(conf.InScope(cli.Docs) || conf.InScope(cli.Filepaths) || conf.InScope(cli.Metadata)) {
			ui.Error(nonInteractiveMsg)
		}
	}

	unsynced := Run(conf)
	if len(unsynced) > 0 {
		explain := map[string]string{
			cli.Docs:      "have unsynced docs",
			cli.Filepaths: "have unsynced filepaths",
			cli.Metadata:  "have unsynced metadata",
			cli.Tests:     "are missing test cases",
		}
		for _, kind := range unsynced {
			ui.LogNormal("[warn] some exercises " + explain[kind])
		}
		ui.Exit(1)
	}
	wording := "Every exercise"
	if conf.Exercise != "" {
		wording = "The `" + conf.Exercise + "` exercise"
	}
	if conf.FullScope() {
		ui.LogNormal(wording + " has up-to-date docs, filepaths, metadata, and tests!")
	} else {
		for _, kind := range conf.Scope {
			ui.LogNormal(wording + " has up-to-date " + kind + "!")
		}
	}
	ui.Exit(0)
}

// writeFiles writes each file, after checking that its path ends in suffix.
func writeFiles(files []file, suffixes ...string) {
	for _, f := range files {
		ok := false
		for _, suffix := range suffixes {
			ok = ok || strings.HasSuffix(f.path, filepath.FromSlash(suffix))
		}
		if !ok {
			ui.Fatal("Unexpected path before writing: " + f.path)
		}
		mustWrite(f.path, f.contents)
	}
}

type file struct {
	path     string
	contents string
}

// mustWrite writes contents to path, creating its directory if needed.
func mustWrite(path, contents string) {
	if err := os.MkdirAll(parentDir(path), 0o755); err != nil {
		ui.Error(err.Error())
	}
	if err := os.WriteFile(path, []byte(contents), 0o644); err != nil {
		ui.Error(err.Error())
	}
}

func parentDir(path string) string { return filepath.Dir(path) }

func plural(n int) string {
	if n > 1 {
		return "s"
	}
	return ""
}
