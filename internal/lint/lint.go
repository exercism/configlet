// Package lint checks that a track's configuration is valid.
package lint

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/exercism/configlet/internal/jsonv"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

const docsURL = "https://exercism.org/docs/building/configlet/lint"

// Lint runs `configlet lint` on the track at trackDir.
func Lint(trackDir string) {
	ui.Echo("The lint command is under development.\n" +
		"To check your track using the latest linting rules,\n" +
		"please regularly update configlet and re-run this command.\n")

	// Run every check, even after one fails, to show every problem.
	ok := allTrue(
		isTrackConfigValid(trackDir),
		subdirsContain(paths.Join(trackDir, "exercises", "concept"),
			".docs/hints.md", ".docs/instructions.md", ".docs/introduction.md"),
		subdirsContain(paths.Join(trackDir, "exercises", "practice"), ".docs/instructions.md"),
		subdirsContain(paths.Join(trackDir, "concepts"), "about.md", "introduction.md"),
		everyConcept(trackDir, "links.json", true, isValidLinksFile),
		everyConcept(trackDir, ".meta/config.json", false, isValidConceptConfig),
		everyExerciseConfig(trackDir, "concept"),
		everyExerciseConfig(trackDir, "practice"),
		everyApproachAndArticle(trackDir),
		dirContains(paths.Join(trackDir, "exercises", "shared", ".docs"), "help.md", "tests.md"),
		trackDocsExist(trackDir),
	)

	if !ok {
		ui.Echo("Configlet detected at least one problem.\n" +
			"For more information on resolving the problems, please see the documentation:\n" + docsURL)
		ui.Exit(1)
	}
	ui.Echo(`Basic linting finished successfully:
- config.json exists and is valid JSON
- config.json has these valid fields:
    language, slug, active, blurb, version, status, online_editor, key_features, tags
- Every concept has the required .md files
- Every concept has a valid links.json file
- Every concept has a valid .meta/config.json file
- Every concept exercise has the required .md files
- Every concept exercise has a valid .meta/config.json file
- Every practice exercise has the required .md files
- Every practice exercise has a valid .meta/config.json file
- Every approach and article is valid
- Required track docs are present
- Required shared exercise docs are present`)
	if ui.PrintedWarn {
		ui.Echo("")
		ui.WarnNoBlankLine("Configlet produced at least one warning.\n"+
			"These warnings might become errors in a future configlet release.\n"+
			"For more information, please see the documentation:", docsURL)
	}
}

func trackDocsExist(trackDir string) bool {
	dir := paths.Join(trackDir, "docs")
	ok := dirContains(dir, "ABOUT.md", "INSTALLATION.md", "LEARNING.md", "RESOURCES.md", "SNIPPET.txt", "TESTS.md")
	// An active track also needs the snippet that the website shows during
	// sign-up. Check it separately, so that a missing `docs` directory is
	// reported only once.
	if paths.DirExists(dir) && isActiveTrack(trackDir) && !dirContains(dir, "SIGN_UP_SNIPPET.txt") {
		ok = false
	}
	return ok
}

func isActiveTrack(trackDir string) bool {
	data, err := os.ReadFile(paths.Join(trackDir, "config.json"))
	if err != nil {
		return false
	}
	j, err := jsonv.Parse(string(data), "input")
	return err == nil && j.Kind == jsonv.Object && j.Get("active").GetBool()
}

// everyConcept checks the file at name in each concept directory.
func everyConcept(trackDir, name string, allowEmptyArray bool, check func(*jsonv.Node, string) bool) bool {
	ok := true
	for _, dir := range paths.Subdirs(paths.Join(trackDir, "concepts")) {
		path := paths.Join(dir, name)
		if j := parseJSONFile(path, &ok, allowEmptyArray); j != nil && !check(j, path) {
			ok = false
		}
	}
	return ok
}

func isValidLinksFile(data *jsonv.Node, path string) bool {
	return isArrayOf(data, jsonRoot, path, isValidLink, rule{optional: true, emptyOK: true})
}

func isValidLink(data *jsonv.Node, context, path string) bool {
	if !isObject(data, context, path, rule{}) {
		return fail("At least one element of the top-level array is not an object: "+data.String(), path, "")
	}
	return allTrue(
		hasString(data, "url", path, rule{context: context, url: true}),
		hasString(data, "description", path, rule{context: context}),
		hasString(data, "icon_url", path, rule{context: context, optional: true, url: true}),
	)
}

func isValidConceptConfig(data *jsonv.Node, path string) bool {
	if !isObject(data, jsonRoot, path, rule{}) {
		return false
	}
	return allTrue(
		hasString(data, "blurb", path, rule{maxChars: 350}),
		hasArrayOfStrings(data, "authors", path, rule{uniqueValues: true}),
		hasArrayOfStrings(data, "contributors", path, rule{optional: true, uniqueValues: true}),
	)
}

func everyExerciseConfig(trackDir, kind string) bool {
	ok := true
	for _, dir := range paths.Subdirs(paths.Join(trackDir, "exercises", kind)) {
		path := paths.Join(dir, ".meta", "config.json")
		if j := parseJSONFile(path, &ok, false); j != nil && !isValidExerciseConfig(j, kind, path, dir) {
			ok = false
		}
	}
	return ok
}

func isValidExerciseConfig(data *jsonv.Node, kind, path, dir string) bool {
	if !isObject(data, jsonRoot, path, rule{}) {
		return false
	}
	example, authors := "example", rule{optional: true, uniqueValues: true}
	// A Concept Exercise can have `forked_from`, and a Practice Exercise `test_runner`.
	kindSpecific := func() bool { return hasBoolean(data, "test_runner", path, rule{optional: true}) }
	if kind == "concept" {
		example = "exemplar"
		authors.optional = false
		kindSpecific = func() bool {
			return hasArrayOfStrings(data, "forked_from", path, rule{optional: true, uniqueValues: true})
		}
	}
	return allTrue(
		hasString(data, "blurb", path, rule{maxChars: 350}),
		hasString(data, "source", path, rule{optional: true}),
		hasString(data, "source_url", path, rule{optional: true, url: true}),
		hasArrayOfStrings(data, "authors", path, authors),
		hasArrayOfStrings(data, "contributors", path, rule{optional: true, uniqueValues: true}),
		hasValidFiles(data, path, dir, example),
		hasString(data, "language_versions", path, rule{optional: true}),
		kindSpecific(),
		hasValidRepresenter(data, path),
		hasString(data, "icon", path, rule{optional: true, kebab: true}),
	)
}

func hasValidFiles(data *jsonv.Node, path, dir, example string) bool {
	const k = "files"
	if !hasObject(data, k, path, rule{}) {
		return false
	}
	d, r := data.Get(k), rule{context: k}
	opt := rule{context: k, optional: true}
	return allTrue(
		hasArrayOfFiles(d, "solution", path, dir, r),
		hasArrayOfFiles(d, "test", path, dir, r),
		hasArrayOfFiles(d, example, path, dir, r),
		hasArrayOfFiles(d, "editor", path, dir, opt),
		hasArrayOfFiles(d, "invalidator", path, dir, opt),
	)
}

func hasValidRepresenter(data *jsonv.Node, path string) bool {
	const k = "representer"
	if !data.Has(k) {
		return true
	}
	return hasObject(data, k, path, rule{}) &&
		hasInteger(data.Get(k), "version", path, rule{context: k, min: 1, max: 1000})
}

// everyApproachAndArticle checks the .approaches and .articles directories of
// every exercise.
func everyApproachAndArticle(trackDir string) bool {
	ok := true
	for _, kind := range []string{"concept", "practice"} {
		for _, dir := range paths.Subdirs(paths.Join(trackDir, "exercises", kind)) {
			for _, docKind := range []string{".approaches", ".articles"} {
				if !isConfigMissingOrValid(dir, docKind) {
					ok = false
				}
				if !isEverySnippetValid(dir, docKind) {
					ok = false
				}
			}
		}
	}
	return ok
}

func snippetName(docKind string) string {
	if docKind == ".approaches" {
		return "snippet.txt"
	}
	return "snippet.md"
}

func isConfigMissingOrValid(exerciseDir, docKind string) bool {
	ok := true
	dir := paths.Join(exerciseDir, docKind)
	path := paths.Join(dir, "config.json")
	if paths.FileExists(path) {
		if j := parseJSONFile(path, &ok, false); j != nil && !isValidDocsConfig(j, path, docKind) {
			ok = false
		}
		return ok
	}
	if docKind == ".approaches" && paths.FileExists(paths.Join(dir, "introduction.md")) {
		ok = fail("The below directory has an 'introduction.md' file, but does not contain a 'config.json' file", dir, "")
	}
	for _, sub := range paths.Subdirs(dir) {
		ok = fail(fmt.Sprintf("The below directory has a '%s' subdirectory, but does not contain a "+
			"'config.json' file", filepath.Base(sub)), dir, "")
	}
	return ok
}

func isValidDocsConfig(data *jsonv.Node, path, docKind string) bool {
	if !isObject(data, jsonRoot, path, rule{}) {
		return false
	}
	k := docKind[1:]
	intro := true
	if docKind == ".approaches" {
		intro = hasValidIntroduction(data, path)
	}
	check := func(d *jsonv.Node, context, path string) bool {
		return isValidApproachOrArticle(d, context, path, docKind == ".approaches")
	}
	ok := allTrue(intro, hasArrayOf(data, k, path, check, rule{optional: true}))
	if !ok {
		return false
	}
	var slugs []string
	if list := data.Get(k); list != nil && list.Kind == jsonv.Array {
		for _, e := range list.Elems {
			if s := e.Get("slug"); s != nil && s.Kind == jsonv.String {
				slugs = append(slugs, s.Str)
			}
		}
	}
	for _, sub := range paths.Subdirs(filepath.Dir(path)) {
		if name := filepath.Base(sub); !slices.Contains(slugs, name) {
			ok = fail(fmt.Sprintf("There is no '%s.slug' key with the value '%s', but a sibling directory "+
				"exists with that name", k, name), path, "")
		}
	}
	return ok
}

// checkFile checks that path exists and is not empty.
func checkFile(path, msgMissing string) bool {
	info, err := os.Stat(path)
	switch {
	case err != nil || info.IsDir():
		return fail(msgMissing, path, "")
	case info.Size() == 0:
		return fail("The below file is empty", path, "")
	}
	return true
}

func hasValidIntroduction(data *jsonv.Node, path string) bool {
	const k = "introduction"
	ok := false
	if hasObject(data, k, path, rule{optional: true}) {
		d := data.Get(k)
		if d == nil {
			// Earlier configlet versions stopped here, so keep doing so.
			ui.Error("key not found: " + k)
		}
		ok = allTrue(
			hasArrayOfStrings(d, "authors", path, rule{context: k, uniqueValues: true}),
			hasArrayOfStrings(d, "contributors", path, rule{context: k, optional: true}),
		)
	}
	if data.Has(k) {
		intro := paths.Join(filepath.Dir(path), "introduction.md")
		if !checkFile(intro, "The config.json 'introduction' object is present, but there is no "+
			"corresponding introduction file at the below location") {
			ok = false
		}
	}
	return ok
}

func isValidApproachOrArticle(data *jsonv.Node, context, path string, checkTags bool) bool {
	if !isObject(data, context, path, rule{}) {
		return false
	}
	ok := allTrue(
		hasString(data, "uuid", path, rule{context: context, uuid: true}),
		hasString(data, "slug", path, rule{context: context, kebab: true}),
		hasString(data, "title", path, rule{context: context, maxChars: 255}),
		hasString(data, "blurb", path, rule{context: context, maxChars: 280}),
		hasArrayOfStrings(data, "authors", path, rule{context: context, uniqueValues: true}),
		hasArrayOfStrings(data, "contributors", path, rule{context: context, optional: true}),
		!checkTags || hasValidAnalyzerTags(data, path),
	)
	if !ok {
		return false
	}
	slug := data.Get("slug").Str
	docDir := filepath.Dir(path)
	slugDir := paths.Join(docDir, slug)
	start := fmt.Sprintf("A config.json '%s.slug' value is '%s', but there is no corresponding ", context, slug)
	if !paths.DirExists(slugDir) {
		ok = fail(start+"directory at the below location", slugDir, "")
	}
	if !checkFile(paths.Join(slugDir, "content.md"), start+"content file at the below location") {
		ok = false
	}
	snippet := "snippet.md"
	if strings.HasSuffix(docDir, ".approaches") {
		snippet = "snippet.txt"
	}
	if !checkFile(paths.Join(slugDir, snippet), start+"snippet file at the below location") {
		ok = false
	}
	return ok
}

// countLines counts the lines in s, including a final line without a newline.
// For articles, it skips the lines that open or close a code fence.
func countLines(s, docKind string) int {
	if s == "" {
		return 0
	}
	n := 0
	for _, line := range splitLines(s) {
		if !(strings.HasPrefix(line, "```") && docKind == ".articles") {
			n++
		}
	}
	if s[len(s)-1] == '\n' {
		n--
	}
	return n
}

// splitLines splits s at "\r\n", "\n" or "\r".
func splitLines(s string) []string {
	return strings.Split(strings.ReplaceAll(strings.ReplaceAll(s, "\r\n", "\n"), "\r", "\n"), "\n")
}

func isEverySnippetValid(exerciseDir, docKind string) bool {
	ok := true
	for _, dir := range paths.Subdirs(paths.Join(exerciseDir, docKind)) {
		path := paths.Join(dir, snippetName(docKind))
		if !paths.FileExists(path) {
			continue
		}
		data, _ := os.ReadFile(path)
		if n := countLines(string(data), docKind); n > 8 {
			ok = fail(fmt.Sprintf("The file is %d lines long, but it must be at most 8 lines long", n), path, "")
		}
	}
	return ok
}
