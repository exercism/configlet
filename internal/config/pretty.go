package config

import (
	"bytes"
	"encoding/json"
	"slices"

	"github.com/exercism/configlet/internal/jsonfile"
	"github.com/exercism/configlet/internal/ui"
)

// Pretty modes for an exercise config: Sync keeps the optional keys in the
// file, and Fmt drops the optional keys that have no effect.
const (
	Sync = "sync"
	Fmt  = "fmt"
)

// Pretty returns e as the contents of a .meta/config.json file.
func (e ExerciseConfig) Pretty(mode string) string {
	e.Authors = orEmpty(e.Authors)
	e.Files.Solution = orEmpty(e.Files.Solution)
	e.Files.Test = orEmpty(e.Files.Test)
	if e.Kind == "concept" {
		e.Files.Example, e.TestRunner = nil, nil
	} else {
		e.Files.Exemplar, e.ForkedFrom = nil, nil
	}
	if mode == Fmt {
		if e.Contributors != nil && len(*e.Contributors) == 0 {
			e.Contributors = nil
		}
		if e.ForkedFrom != nil && len(*e.ForkedFrom) == 0 {
			e.ForkedFrom = nil
		}
		// An omitted `test_runner` implies true.
		if e.TestRunner != nil && *e.TestRunner {
			e.TestRunner = nil
		}
		var custom map[string]json.RawMessage
		if json.Unmarshal(e.Custom, &custom) != nil || len(custom) == 0 {
			e.Custom = nil
		}
	}
	if e.Custom != nil && !bytes.HasPrefix(bytes.TrimSpace(e.Custom), []byte("{")) {
		ui.Fatal("The value of a `custom` key is not a JSON object:\n" + string(e.Custom))
	}
	return jsonfile.Marshal(e)
}

// orEmpty returns an empty list for nil, so that it is written as [].
func orEmpty(v []string) []string {
	if v == nil {
		return []string{}
	}
	return v
}

// Pretty returns c as the contents of an .approaches/config.json file.
func (c *ApproachesConfig) Pretty() string { return jsonfile.Marshal(c) }

// Pretty returns c as the contents of an .articles/config.json file.
func (c *ArticlesConfig) Pretty() string { return jsonfile.Marshal(c) }

// Pretty returns t as the contents of a track config.json file, in the
// canonical form.
func (t TrackConfig) Pretty() string {
	t.Tags = slices.Clone(t.Tags)
	slices.Sort(t.Tags)
	return jsonfile.Marshal(t)
}
