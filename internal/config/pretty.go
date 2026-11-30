package config

import (
	"slices"
	"strconv"
	"strings"

	"github.com/exercism/configlet/internal/jsonv"
	"github.com/exercism/configlet/internal/ui"
)

// writer builds pretty-printed JSON. Each value is written with a trailing
// comma, and the comma before a closing bracket is removed.
type writer struct {
	b      []byte
	indent int
}

func newDocument() *writer { return &writer{b: []byte{'{'}, indent: 1} }

func (w *writer) write(s string) { w.b = append(w.b, s...) }

func (w *writer) newline() {
	w.b = append(w.b, '\n')
	for range w.indent {
		w.b = append(w.b, "  "...)
	}
}

func (w *writer) key(k string) {
	w.newline()
	w.write(jsonv.Quote(k) + ": ")
}

func (w *writer) removeComma() {
	if n := len(w.b); n > 0 && w.b[n-1] == ',' {
		w.b = w.b[:n-1]
	}
}

func (w *writer) str(k, v string) {
	w.key(k)
	w.write(jsonv.Quote(v) + ",")
}

func (w *writer) boolean(k string, v bool) {
	w.key(k)
	w.write(strconv.FormatBool(v) + ",")
}

func (w *writer) integer(k string, v int) {
	w.key(k)
	w.write(strconv.Itoa(v) + ",")
}

func (w *writer) null(k string) {
	w.key(k)
	w.write("null,")
}

func (w *writer) array(k string, items []string) {
	w.key(k)
	if len(items) == 0 {
		w.write("[],")
		return
	}
	w.write("[")
	w.indent++
	for i, item := range items {
		if i > 0 {
			w.write(",")
		}
		w.newline()
		w.write(jsonv.Quote(item))
	}
	w.indent--
	w.newline()
	w.write("],")
}

// open starts an object or array. If k is empty, it starts an array item.
func (w *writer) open(k string, bracket string) {
	if k == "" {
		w.newline()
	} else {
		w.key(k)
	}
	w.write(bracket)
	w.indent++
}

func (w *writer) close(bracket string) {
	w.removeComma()
	w.indent--
	w.newline()
	w.write(bracket)
}

// document returns the finished JSON file contents.
func (w *writer) document() string {
	w.removeComma()
	return string(w.b) + "\n}\n"
}

func (w *writer) tags(t *Tags) {
	if t.empty() {
		return
	}
	w.open("tags", "{")
	for _, kv := range []struct {
		k string
		v []string
	}{{"all", t.All}, {"any", t.Any}, {"not", t.Not}} {
		if len(kv.v) > 0 {
			w.array(kv.k, kv.v)
		}
	}
	w.close("},")
}

// Pretty modes for an exercise config: Sync keeps the original key order and
// adds missing required keys, and Fmt uses the canonical key order.
const (
	Sync = "sync"
	Fmt  = "fmt"
)

func (f *ExerciseFiles) keyOrder(kind, mode string) []string {
	ex := "example"
	if kind == "concept" {
		ex = "exemplar"
	}
	if mode == Fmt || len(f.KeyOrder) == 0 {
		keys := []string{"solution", "test", ex}
		if len(f.Editor) > 0 {
			keys = append(keys, "editor")
		}
		if len(f.Invalidator) > 0 {
			keys = append(keys, "invalidator")
		}
		return keys
	}
	keys := slices.Clone(f.KeyOrder)
	insertAfter := func(key, after string) {
		if !slices.Contains(keys, key) {
			keys = slices.Insert(keys, slices.Index(keys, after)+1, key)
		}
	}
	insertAfter("solution", "")
	insertAfter("test", "solution")
	insertAfter(ex, "test")
	if len(f.Editor) > 0 {
		insertAfter("editor", ex)
	}
	if len(f.Invalidator) > 0 && !slices.Contains(keys, "invalidator") {
		keys = append(keys, "invalidator")
	}
	return keys
}

func (w *writer) files(f *ExerciseFiles, kind, mode string) {
	w.open("files", "{")
	for _, k := range f.keyOrder(kind, mode) {
		switch {
		case k == "solution":
			w.array(k, f.Solution)
		case k == "test":
			w.array(k, f.Test)
		case k == "exemplar" && kind == "concept":
			w.array(k, f.Exemplar)
		case k == "example" && kind == "practice":
			w.array(k, f.Example)
		case k == "editor":
			w.array(k, f.Editor)
		case k == "invalidator":
			w.array(k, f.Invalidator)
		}
	}
	w.close("},")
}

func (e *ExerciseConfig) keyOrder(mode string) []string {
	if mode == Sync {
		if len(e.KeyOrder) == 0 {
			return []string{"authors", "files", "blurb"}
		}
		keys := slices.Clone(e.KeyOrder)
		if !slices.Contains(keys, "authors") {
			keys = slices.Insert(keys, 0, "authors")
		}
		if !slices.Contains(keys, "files") {
			i := slices.Index(keys, "contributors")
			if i < 0 {
				i = slices.Index(keys, "authors")
			}
			keys = slices.Insert(keys, i+1, "files")
		}
		if !slices.Contains(keys, "blurb") {
			i := len(keys)
			for _, k := range []string{"source", "source_url", "custom"} {
				if j := slices.Index(keys, k); j >= 0 {
					i = j
					break
				}
			}
			keys = slices.Insert(keys, i, "blurb")
		}
		return keys
	}
	keys := []string{"authors"}
	add := func(cond bool, k string) {
		if cond {
			keys = append(keys, k)
		}
	}
	add(e.Contributors != nil && len(*e.Contributors) > 0, "contributors")
	keys = append(keys, "files")
	add(e.LanguageVersions != "", "language_versions")
	add(e.Kind == "concept" && e.ForkedFrom != nil && len(*e.ForkedFrom) > 0, "forked_from")
	// An omitted `test_runner` implies true.
	add(e.Kind == "practice" && e.TestRunner != nil && !*e.TestRunner, "test_runner")
	add(e.Representer != nil, "representer")
	add(e.Icon != "", "icon")
	keys = append(keys, "blurb")
	add(e.Source != nil, "source")
	add(e.SourceURL != nil, "source_url")
	add(e.Custom != nil && e.Custom.Len() > 0, "custom")
	return keys
}

// Pretty returns e as the contents of a .meta/config.json file.
func (e *ExerciseConfig) Pretty(mode string) string {
	w := newDocument()
	for _, k := range e.keyOrder(mode) {
		switch k {
		case "authors":
			w.array(k, e.Authors)
		case "contributors":
			if e.Contributors != nil {
				w.array(k, *e.Contributors)
			} else {
				w.null(k)
			}
		case "files":
			w.files(&e.Files, e.Kind, mode)
		case "language_versions":
			w.str(k, e.LanguageVersions)
		case "forked_from":
			if e.Kind != "concept" {
			} else if e.ForkedFrom != nil {
				w.array(k, *e.ForkedFrom)
			} else {
				w.null(k)
			}
		case "test_runner":
			if e.Kind != "practice" {
			} else if e.TestRunner != nil {
				w.boolean(k, *e.TestRunner)
			} else {
				w.null(k)
			}
		case "representer":
			if e.Representer != nil {
				w.open(k, "{")
				w.integer("version", e.Representer.Version)
				w.close("},")
			}
		case "icon":
			w.str(k, e.Icon)
		case "blurb":
			w.str(k, e.Blurb)
		case "source":
			if e.Source != nil {
				w.str(k, *e.Source)
			}
		case "source_url":
			if e.SourceURL != nil {
				w.str(k, *e.SourceURL)
			}
		case "custom":
			if e.Custom == nil {
				w.null(k)
			} else {
				w.custom(k, e.Custom)
			}
		}
	}
	return w.document()
}

// custom writes the `custom` object. Like every earlier configlet, it writes
// no comma after the object, so a key after `custom` makes invalid JSON.
func (w *writer) custom(k string, v *jsonv.Node) {
	if v.Kind != jsonv.Object {
		ui.Fatal("The value of a `" + k + "` key is not a JSON object:\n" + v.Pretty())
	}
	w.key(k)
	w.write(strings.ReplaceAll(v.Pretty(), "\n", "\n"+strings.Repeat("  ", w.indent)))
}

// Pretty returns c as the contents of an .approaches/config.json file.
func (c *ApproachesConfig) Pretty() string {
	w := newDocument()
	if len(c.Introduction.Authors) > 0 {
		w.open("introduction", "{")
		w.array("authors", c.Introduction.Authors)
		if len(c.Introduction.Contributors) > 0 {
			w.array("contributors", c.Introduction.Contributors)
		}
		w.close("},")
	}
	if len(c.Approaches) > 0 {
		w.open("approaches", "[")
		for _, a := range c.Approaches {
			w.open("", "{")
			w.article(Article{a.UUID, a.Slug, a.Title, a.Blurb, a.Authors, a.Contributors})
			w.tags(a.Tags)
			w.close("},")
		}
		w.close("]")
	}
	return w.document()
}

func (w *writer) article(a Article) {
	w.str("uuid", a.UUID)
	w.str("slug", a.Slug)
	w.str("title", a.Title)
	w.str("blurb", a.Blurb)
	w.array("authors", a.Authors)
	if len(a.Contributors) > 0 {
		w.array("contributors", a.Contributors)
	}
}

// Pretty returns c as the contents of an .articles/config.json file.
func (c *ArticlesConfig) Pretty() string {
	w := newDocument()
	if len(c.Articles) > 0 {
		w.open("articles", "[")
		for _, a := range c.Articles {
			w.open("", "{")
			w.article(a)
			w.close("},")
		}
		w.close("]")
	}
	return w.document()
}

// Pretty returns t as the contents of a track config.json file, in the
// canonical form.
func (t *TrackConfig) Pretty() string {
	w := newDocument()
	if t.Language != "" {
		w.str("language", t.Language)
	}
	if t.Slug != "" {
		w.str("slug", t.Slug)
	}
	w.boolean("active", t.Active)

	w.open("status", "{")
	w.boolean("concept_exercises", t.Status.ConceptExercises)
	w.boolean("test_runner", t.Status.TestRunner)
	w.boolean("representer", t.Status.Representer)
	w.boolean("analyzer", t.Status.Analyzer)
	w.close("},")

	if t.Blurb != "" {
		w.str("blurb", t.Blurb)
	}
	w.integer("version", t.Version)

	w.open("online_editor", "{")
	w.str("indent_style", t.OnlineEditor.IndentStyle.String())
	w.integer("indent_size", t.OnlineEditor.IndentSize)
	if t.OnlineEditor.HighlightjsLanguage != "" {
		w.str("highlightjs_language", t.OnlineEditor.HighlightjsLanguage)
	}
	w.close("},")

	if t.TestRunner.AverageRunTime > 0 {
		w.open("test_runner", "{")
		w.integer("average_run_time", t.TestRunner.AverageRunTime)
		w.close("},")
	}

	f := t.Files
	if len(f.Solution)+len(f.Test)+len(f.Exemplar)+len(f.Example)+len(f.Editor)+len(f.Invalidator) > 0 {
		w.open("files", "{")
		for _, kv := range []struct {
			k string
			v []string
		}{{"solution", f.Solution}, {"test", f.Test}, {"example", f.Example},
			{"exemplar", f.Exemplar}, {"editor", f.Editor}, {"invalidator", f.Invalidator}} {
			if len(kv.v) > 0 {
				w.array(kv.k, kv.v)
			}
		}
		w.close("},")
	}

	ex := t.Exercises
	if len(ex.Concept)+len(ex.Practice)+len(ex.Foregone) > 0 {
		w.open("exercises", "{")
		if len(ex.Concept) > 0 {
			w.open("concept", "[")
			for _, e := range ex.Concept {
				w.open("", "{")
				w.str("slug", e.Slug)
				w.str("name", e.Name)
				w.str("uuid", e.UUID)
				w.array("concepts", e.Concepts)
				w.array("prerequisites", e.Prerequisites)
				if e.Status != StatusMissing {
					w.str("status", e.Status.String())
				}
				w.close("},")
			}
			w.close("],")
		}
		if len(ex.Practice) > 0 {
			w.open("practice", "[")
			for _, e := range ex.Practice {
				w.open("", "{")
				w.str("slug", e.Slug)
				w.str("name", e.Name)
				if e.ProblemSpecificationsSlug != nil {
					w.str("problem_specifications_slug", *e.ProblemSpecificationsSlug)
				}
				w.str("uuid", e.UUID)
				w.array("practices", e.Practices)
				w.array("prerequisites", e.Prerequisites)
				w.integer("difficulty", e.Difficulty)
				if e.Status != StatusMissing {
					w.str("status", e.Status.String())
				}
				if e.Topics != nil && len(*e.Topics) > 0 {
					w.array("topics", *e.Topics)
				}
				w.close("},")
			}
			w.close("],")
		}
		if len(ex.Foregone) > 0 {
			w.array("foregone", ex.Foregone)
		}
		w.close("},")
	}

	if len(t.Concepts) > 0 {
		w.open("concepts", "[")
		for _, c := range t.Concepts {
			w.open("", "{")
			w.str("uuid", c.UUID)
			w.str("slug", c.Slug)
			w.str("name", c.Name)
			w.tags(c.Tags)
			w.close("},")
		}
		w.close("],")
	}

	if len(t.KeyFeatures) > 0 {
		w.open("key_features", "[")
		for _, k := range t.KeyFeatures {
			w.open("", "{")
			w.str("title", k.Title)
			w.str("content", k.Content)
			w.str("icon", k.Icon)
			w.close("},")
		}
		w.close("],")
	}

	if len(t.Tags) > 0 {
		tags := slices.Clone(t.Tags)
		slices.Sort(tags)
		w.array("tags", tags)
	}
	return w.document()
}
