package sync

import (
	"fmt"
	"os"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/BurntSushi/toml"

	"github.com/exercism/configlet/internal/cli"
	"github.com/exercism/configlet/internal/jsonfile"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/probspecs"
	"github.com/exercism/configlet/internal/ui"
)

type testCase struct {
	probspecs.TestCase
	reimplements *testCase
}

// exercise holds a Practice Exercise's canonical test cases, and whether its
// tests.toml includes, excludes or lacks each one.
type exercise struct {
	slug     string
	cases    []*testCase
	included map[string]bool
	excluded map[string]bool
	missing  map[string]bool
}

// testsFile is a parsed tests.toml file: a table for each test case UUID.
type testsFile struct {
	uuids  []string
	tables map[string]map[string]any
	keys   map[string][]string // The keys of each table, in order.
}

func readTestsFile(path string) *testsFile {
	if !paths.FileExists(path) {
		return nil
	}
	var raw map[string]any
	md, err := toml.DecodeFile(path, &raw)
	if err != nil {
		ui.Fatal(fmt.Sprintf("\nError: A 'tests.toml' file contains invalid TOML:\n%s\n\n"+
			"The expected 'tests.toml' format is documented in\n"+
			"https://exercism.org/docs/building/configlet/sync#h-tests", err))
	}
	f := &testsFile{tables: map[string]map[string]any{}, keys: map[string][]string{}}
	for _, k := range md.Keys() {
		switch len(k) {
		case 1:
			if t, ok := raw[k[0]].(map[string]any); ok {
				f.uuids = append(f.uuids, k[0])
				f.tables[k[0]] = t
			}
		case 2:
			f.keys[k[0]] = append(f.keys[k[0]], k[1])
		}
	}
	return f
}

func testsPath(trackDir, slug string) string {
	return paths.Join(trackDir, "exercises", "practice", slug, ".meta", "tests.toml")
}

// practiceSlugs returns the slugs of the track's Practice Exercises that are
// not deprecated, in alphabetical order.
func practiceSlugs(trackDir string) []string {
	path := paths.Join(trackDir, "config.json")
	if !paths.FileExists(path) {
		ui.Fatal("Error: file does not exist:\n" + path)
	}
	data, _ := os.ReadFile(path)
	var track struct {
		Exercises *struct {
			Practice []struct {
				Slug   string `json:"slug"`
				Status string `json:"status"`
			} `json:"practice"`
		} `json:"exercises"`
	}
	if err := jsonfile.Unmarshal(data, &track); err != nil {
		ui.Error(path + ": " + err.Error())
	}
	if track.Exercises == nil {
		ui.Fatal("Error: file does not have an `exercises` key:\n" + path)
	}
	var slugs []string
	for _, e := range track.Exercises.Practice {
		if e.Slug != "" && e.Status != "deprecated" {
			slugs = append(slugs, e.Slug)
		}
	}
	slices.Sort(slugs)
	return slugs
}

// PracticeExercise is a track's Practice Exercise, with the test cases that
// its tests.toml includes and excludes.
type PracticeExercise struct {
	Slug     string
	Included map[string]bool
	Excluded map[string]bool
}

// FindPracticeExercises returns the track's Practice Exercises that are not
// deprecated, in alphabetical order. If exercise is not empty, it returns
// only that exercise.
func FindPracticeExercises(trackDir, exercise string) []PracticeExercise {
	var result []PracticeExercise
	for _, slug := range practiceSlugs(trackDir) {
		if exercise != "" && exercise != slug {
			continue
		}
		p := PracticeExercise{Slug: slug, Included: map[string]bool{}, Excluded: map[string]bool{}}
		path := testsPath(trackDir, slug)
		if f := readTestsFile(path); f != nil {
			for _, uuid := range f.uuids {
				include, ok := f.tables[uuid]["include"]
				if !ok {
					p.Included[uuid] = true
				} else if b, ok := include.(bool); !ok {
					fmt.Fprintf(os.Stderr, "Error: the value of an `include` key is `%s`, "+
						"but it must be a bool:\n%s\n", tomlString(include), path)
				} else if b {
					p.Included[uuid] = true
				} else {
					p.Excluded[uuid] = true
				}
			}
		}
		result = append(result, p)
	}
	return result
}

// findExercises returns the Practice Exercises to sync tests for, with their
// canonical test cases.
func findExercises(conf *cli.Conf, probSpecsDir string, specSlug func(string) string) []*exercise {
	var exercises []*exercise
	for _, p := range FindPracticeExercises(conf.TrackDir, conf.Exercise) {
		e := &exercise{slug: p.Slug, included: map[string]bool{}, excluded: map[string]bool{},
			missing: map[string]bool{}}
		byUUID := map[string]*testCase{}
		for _, tc := range probspecs.CanonicalTests(probSpecsDir, specSlug(p.Slug)) {
			c := &testCase{TestCase: tc}
			e.cases = append(e.cases, c)
			byUUID[tc.UUID] = c
			switch uuid := tc.UUID; {
			case p.Included[uuid]:
				e.included[uuid] = true
			case p.Excluded[uuid]:
				e.excluded[uuid] = true
			default:
				e.missing[uuid] = true
			}
		}
		for _, c := range e.cases {
			if c.Reimplements != "" {
				c.reimplements = byUUID[c.Reimplements]
			}
		}
		exercises = append(exercises, e)
	}
	return exercises
}

func testCases(n int) string {
	if n == 1 {
		return "test case"
	}
	return "test cases"
}

// tests checks for canonical test cases that are missing from each
// exercise's tests.toml, and adds them if asked.
func (s *syncer) tests(probSpecsDir string, specSlug func(string) string) {
	everySynced := true
	for _, e := range findExercises(s.conf, probSpecsDir, specSlug) {
		switch {
		case len(e.cases) == 0:
			ui.LogDetailed("[skip] " + e.slug + noCanonicalData(s.conf.Update))
		case len(e.missing) == 0:
			ui.LogDetailed("[skip] " + e.slug + upToDate(s.conf.Update))
		case !s.conf.Update:
			s.markUnsynced(cli.Tests)
			ui.LogNormal(fmt.Sprintf("[warn] %s: missing %d %s", e.slug, len(e.missing), testCases(len(e.missing))))
			for _, c := range e.cases {
				if e.missing[c.UUID] {
					ui.LogNormal(fmt.Sprintf("       - %s (%s)", c.Description, c.UUID))
				}
			}
		default:
			s.updateTests(e)
			if len(e.missing) > 0 {
				everySynced = false
			}
		}
	}
	if s.conf.Update {
		if everySynced {
			s.markSynced(cli.Tests)
		} else {
			s.markUnsynced(cli.Tests)
		}
	}
}

func noCanonicalData(update bool) string {
	if update {
		return " does not have canonical data"
	}
	return ": does not have canonical data"
}

func upToDate(update bool) string {
	if update {
		return " tests are up to date"
	}
	return ": tests are up to date"
}

func (s *syncer) updateTests(e *exercise) {
	n := len(e.missing)
	switch s.conf.TestsMode {
	case "include":
		ui.LogNormal(fmt.Sprintf("[info] %s: included %d missing %s", e.slug, n, testCases(n)))
	case "exclude":
		ui.LogNormal(fmt.Sprintf("[info] %s: excluded %d missing %s", e.slug, n, testCases(n)))
	default:
		ui.LogNormal(fmt.Sprintf("[warn] %s: missing %d %s", e.slug, n, testCases(n)))
	}

	for _, c := range e.cases {
		uuid := c.UUID
		if !e.missing[uuid] {
			continue
		}
		switch decide(c, s.conf.TestsMode) {
		case "include":
			e.included[uuid] = true
			delete(e.missing, uuid)
		case "replace":
			e.included[uuid] = true
			delete(e.missing, uuid)
			delete(e.included, c.reimplements.UUID)
			e.excluded[c.reimplements.UUID] = true
		case "exclude":
			e.excluded[uuid] = true
			delete(e.missing, uuid)
		}
	}
	path := testsPath(s.conf.TrackDir, e.slug)
	mustWrite(path, e.toml(readTestsFile(path)))
}

// decide returns whether to include, exclude, skip or replace (include, and
// exclude the test case it reimplements) a missing test case.
func decide(c *testCase, mode string) string {
	switch mode {
	case "include":
		if c.reimplements == nil {
			return "include"
		}
		return "replace"
	case "exclude":
		return "exclude"
	}
	question := "Do you want to include the test case"
	yes := "include"
	msg := "The following test case is missing:\n" + c.Pretty() + "\n\n"
	if c.reimplements != nil {
		msg += "It reimplements this test case:\n" + c.reimplements.Pretty() + "\n\n"
		question = "Do you want to replace the existing test case"
		yes = "replace"
	}
	fmt.Fprintf(os.Stderr, "%s%s ([y]es/[n]o/[s]kip)? ", msg, question)
	answer := strings.ToLower(ui.ReadLine())
	result := "skip"
	switch answer {
	case "y", "yes":
		result = yes
	case "n", "no":
		result = "exclude"
	case "s", "skip":
	default:
		fmt.Fprintln(os.Stderr, "Unknown response. Skipping test case...")
	}
	fmt.Fprint(os.Stderr, "\n\n")
	return result
}

const tomlHeader = `# This is an auto-generated file.
#
# Regenerating this file via ` + "`configlet sync`" + ` will:
# - Recreate every ` + "`description`" + ` key/value pair
# - Recreate every ` + "`reimplements`" + ` key/value pair, where they exist in problem-specifications
# - Remove any ` + "`include = true`" + ` key/value pair (an omitted ` + "`include`" + ` key implies inclusion)
# - Preserve any other key/value pair
#
# As user-added comments (using the # character) will be removed when this file
# is regenerated, comments can be added via a ` + "`comment`" + ` key.

`

// toml returns the new contents of the exercise's tests.toml file, given the
// current file (which may be nil). It keeps any key/value pair in the current
// file other than `description`, `include` and `reimplements`.
func (e *exercise) toml(current *testsFile) string {
	var b strings.Builder
	b.WriteString(tomlHeader)
	for _, c := range e.cases {
		uuid := c.UUID
		if e.missing[uuid] {
			continue
		}
		fmt.Fprintf(&b, "[%s]\ndescription = \"%s\"\n", uuid, c.Description)
		if e.excluded[uuid] {
			b.WriteString("include = false\n")
		}
		if c.reimplements != nil {
			fmt.Fprintf(&b, "reimplements = \"%s\"\n", c.reimplements.UUID)
		}
		if current != nil {
			for _, k := range current.keys[uuid] {
				if k == "description" || k == "include" || k == "reimplements" {
					continue
				}
				fmt.Fprintf(&b, "%s = %s\n", k, prettyTOML(current.tables[uuid][k]))
			}
		}
		b.WriteString("\n")
	}
	s := b.String()
	return s[:len(s)-1]
}

func prettyTOML(v any) string {
	switch v := v.(type) {
	case string:
		if strings.Contains(v, "\n") {
			return "\"\"\"\n" + v + "\"\"\""
		}
		return "\"" + v + "\""
	case []any:
		if len(v) == 0 {
			return "[]"
		}
		s := "[\n"
		for _, item := range v {
			s += "  " + tomlString(item) + ",\n"
		}
		return s + "]"
	}
	return tomlString(v)
}

// tomlString returns v as TOML. Like earlier configlet versions, it doesn't
// escape strings.
func tomlString(v any) string {
	switch v := v.(type) {
	case string:
		return "\"" + v + "\""
	case int64:
		return strconv.FormatInt(v, 10)
	case float64:
		return formatFloat(v)
	case bool:
		return strconv.FormatBool(v)
	case time.Time:
		return v.Format(time.RFC3339Nano)
	case []any:
		var items []string
		for _, item := range v {
			items = append(items, tomlString(item))
		}
		if len(v) > 0 {
			if _, ok := v[0].(map[string]any); ok {
				return strings.Join(items, "\n")
			}
		}
		return "[" + strings.Join(items, ", ") + "]"
	case map[string]any:
		keys := make([]string, 0, len(v))
		for k := range v {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		s := ""
		for _, k := range keys {
			s += k + " = " + tomlString(v[k]) + "\n"
		}
		return s
	}
	return "UNKNOWN"
}

// formatFloat writes f for TOML, with the shortest digits that read back as f. It uses
// plain notation when the decimal point falls within 6 places before or 17
// places after the first digit, and always includes a '.' or an exponent.
// For example: 1.0, 0.000001, 1e-07, 1e+17.
func formatFloat(f float64) string {
	s := strconv.FormatFloat(f, 'e', -1, 64)
	if strings.ContainsAny(s, "IN") { // +Inf, -Inf, NaN
		switch s {
		case "+Inf":
			return "inf"
		case "-Inf":
			return "-inf"
		}
		return "nan"
	}
	sign := ""
	if s[0] == '-' {
		sign, s = "-", s[1:]
	}
	mantissa, expStr, _ := strings.Cut(s, "e")
	digits := strings.Replace(mantissa, ".", "", 1)
	exp, _ := strconv.Atoi(expStr)
	if digits == "0" {
		return sign + "0.0"
	}
	point := exp + 1 // The position of the decimal point after the first digit.
	switch {
	case point <= 0 && point >= -6:
		return sign + "0." + strings.Repeat("0", -point) + digits
	case point > 0 && point <= 17:
		if point >= len(digits) {
			return sign + digits + strings.Repeat("0", point-len(digits)) + ".0"
		}
		return sign + digits[:point] + "." + digits[point:]
	}
	e := strconv.Itoa(exp)
	if exp >= 0 {
		e = "+" + e
	}
	if len(digits) == 1 {
		return sign + digits + "e" + e
	}
	return sign + digits[:1] + "." + digits[1:] + "e" + e
}
