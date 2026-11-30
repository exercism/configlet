// Package info prints a summary of a track.
package info

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/probspecs"
	"github.com/exercism/configlet/internal/ui"
)

type set map[string]bool

func (s set) minus(others ...set) set {
	result := set{}
	for k := range s {
		in := false
		for _, o := range others {
			in = in || o[k]
		}
		if !in {
			result[k] = true
		}
	}
	return result
}

func (s set) sorted() string {
	list := make([]string, 0, len(s))
	for k := range s {
		list = append(list, k)
	}
	sort.Strings(list)
	return strings.Join(list, "\n") + "\n"
}

func header(s string) string {
	if ui.ColorStdout {
		return ui.Blue + s + ui.Reset + "\n"
	}
	return s + "\n"
}

func show(s set, title string) string {
	result := header(title)
	if len(s) > 0 {
		result += s.sorted()
	} else {
		result += "none\n"
	}
	return result + "\n"
}

func conceptsInfo(t *config.TrackConfig) string {
	concepts, prereqs, practices := set{}, set{}, set{}
	for _, c := range t.Concepts {
		concepts[c.Slug] = true
	}
	for _, e := range t.Exercises.Practice {
		for _, p := range e.Prerequisites {
			prereqs[p] = true
		}
		for _, p := range e.Practices {
			practices[p] = true
		}
	}
	result := show(concepts.minus(prereqs), "Concepts that aren't a prerequisite for any Practice Exercise:") +
		show(concepts.minus(practices), "Concepts that aren't practiced by any Practice Exercise:") +
		show(prereqs.minus(practices), "Concepts that are a prerequisite, but aren't practiced by any Practice Exercise:")
	return strings.TrimSuffix(strings.TrimSuffix(result, "\n"), "\r")
}

func unimplemented(t *config.TrackConfig, probSpecsDir string) string {
	with, without := set{}, set{}
	for _, dir := range paths.Subdirs(paths.Join(probSpecsDir, "exercises")) {
		slug := filepath.Base(dir)
		switch {
		case paths.FileExists(paths.Join(dir, ".deprecated")):
		case paths.FileExists(paths.Join(dir, "canonical-data.json")):
			with[slug] = true
		default:
			without[slug] = true
		}
	}
	implemented, foregone := set{}, set{}
	for _, e := range t.Exercises.Practice {
		implemented[e.Slug] = true
	}
	for _, f := range t.Exercises.Foregone {
		foregone[f] = true
	}
	with, without = with.minus(implemented, foregone), without.minus(implemented, foregone)

	result := header(fmt.Sprintf("There are %d non-deprecated exercises in `exercism/problem-specifications` that\n"+
		"are both unimplemented and not in the track config `exercises.foregone` array:", len(with)+len(without)))
	if len(with)+len(without) == 0 {
		return result + "none\n"
	}
	if len(with) > 0 {
		result += "\nWith canonical data:\n" + with.sorted()
	}
	if len(without) > 0 {
		result += "\nWithout canonical data:\n" + without.sorted()
	}
	return result
}

func count[E config.ConceptExercise | config.PracticeExercise](exercises []E, status func(E) config.Status) (visible, wip int) {
	for _, e := range exercises {
		switch s := status(e); {
		case s.Visible():
			visible++
		case s == config.StatusWip:
			wip++
		}
	}
	return visible, wip
}

func summary(t *config.TrackConfig) string {
	c, cWip := count(t.Exercises.Concept, func(e config.ConceptExercise) config.Status { return e.Status })
	p, pWip := count(t.Exercises.Practice, func(e config.PracticeExercise) config.Status { return e.Status })
	return header("Track summary:") + fmt.Sprintf(
		"%3d Concept Exercises (plus %d work-in-progress)\n"+
			"%3d Practice Exercises (plus %d work-in-progress)\n"+
			"%3d Exercises in total (plus %d work-in-progress)\n"+
			"%3d Concepts", c, cWip, p, pWip, c+p, cWip+pWip, len(t.Concepts))
}

// Info runs `configlet info`.
func Info(conf *cli.Conf) {
	path := paths.Join(conf.TrackDir, "config.json")
	data, err := os.ReadFile(path)
	if err != nil {
		msg := "file does not exist: " + path
		if conf.TrackDir == paths.Cwd() {
			msg += "\nBy default, configlet looks for the track config.json file in the current directory.\n" +
				"To specify a different directory, use this option: --track-dir <dir>"
		}
		ui.Error(msg)
	}
	t := config.ParseTrackConfig(string(data))
	probSpecsDir := probspecs.Dir(conf.Offline)
	ui.Echo(conceptsInfo(&t))
	ui.Echo(unimplemented(&t, probSpecsDir))
	ui.Echo(summary(&t))
}
