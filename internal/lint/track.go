package lint

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"sort"
	"strings"

	"github.com/exercism/configlet/internal/config"
	"github.com/exercism/configlet/internal/jsonv"
	"github.com/exercism/configlet/internal/paths"
	"github.com/exercism/configlet/internal/ui"
)

var statuses = []string{"beta", "deprecated", "wip", "active"}

func hasValidStatus(data *jsonv.Node, path string) bool {
	const k = "status"
	if !hasObject(data, k, path, rule{}) {
		return false
	}
	d, r := data.Get(k), rule{context: k}
	return allTrue(
		hasBoolean(d, "concept_exercises", path, r),
		hasBoolean(d, "test_runner", path, r),
		hasBoolean(d, "representer", path, r),
		hasBoolean(d, "analyzer", path, r),
	)
}

func hasValidOnlineEditor(data *jsonv.Node, path string) bool {
	const k = "online_editor"
	if !hasObject(data, k, path, rule{}) {
		return false
	}
	d := data.Get(k)
	return allTrue(
		hasString(d, "indent_style", path, rule{context: k, allowed: []string{"tab", "space"}}),
		hasInteger(d, "indent_size", path, rule{context: k, min: 0, max: 8}),
		hasString(d, "highlightjs_language", path, rule{context: k, optional: true}),
	)
}

func hasValidFilePatterns(data *jsonv.Node, path string) bool {
	const k = "files"
	if !data.Has(k) {
		return true
	}
	if !hasObject(data, k, path, rule{optional: true}) {
		return false
	}
	r := rule{context: k, uniqueValues: true, optional: true, filesPattern: true}
	var checks []bool
	for _, key := range []string{"solution", "test", "example", "exemplar", "editor", "invalidator"} {
		checks = append(checks, hasArrayOfStrings(data.Get(k), key, path, r))
	}
	return allTrue(checks...)
}

func hasValidTestRunner(data *jsonv.Node, path string) bool {
	const s, k = "status", "test_runner"
	if !hasObject(data, s, path, rule{}) || !hasBoolean(data.Get(s), k, path, rule{context: s}) {
		return false
	}
	// Check the `test_runner` object only if `status.test_runner` is true.
	if !data.Get(s).Get(k).GetBool() {
		return true
	}
	return hasObject(data, k, path, rule{}) &&
		hasInteger(data.Get(k), "average_run_time", path, rule{context: k, min: 1, max: 20})
}

func isValidConceptExercise(data *jsonv.Node, context, path string) bool {
	if !isObject(data, context, path, rule{}) {
		return false
	}
	return allTrue(
		hasString(data, "slug", path, rule{context: context, maxChars: 255, kebab: true}),
		hasString(data, "name", path, rule{context: context, maxChars: 255}),
		hasString(data, "uuid", path, rule{context: context, uuid: true}),
		hasArrayOfStrings(data, "concepts", path, rule{context: context, emptyOK: true, kebab: true, uniqueValues: true}),
		hasArrayOfStrings(data, "prerequisites", path, rule{context: context, emptyOK: true, kebab: true, uniqueValues: true}),
		hasString(data, "status", path, rule{context: context, optional: true, allowed: statuses}),
	)
}

func isValidPracticeExercise(data *jsonv.Node, context, path string) bool {
	if !isObject(data, context, path, rule{}) {
		return false
	}
	ok := allTrue(
		hasString(data, "slug", path, rule{context: context, maxChars: 255, kebab: true}),
		hasString(data, "name", path, rule{context: context, maxChars: 255}),
		hasString(data, "problem_specifications_slug", path, rule{context: context, optional: true, maxChars: 255, kebab: true}),
		hasString(data, "uuid", path, rule{context: context, uuid: true}),
		hasInteger(data, "difficulty", path, rule{context: context, min: 1, max: 10}),
		hasArrayOfStrings(data, "practices", path, rule{context: context, emptyOK: true, kebab: true, uniqueValues: true}),
		hasArrayOfStrings(data, "prerequisites", path, rule{context: context, emptyOK: true, kebab: true, uniqueValues: true}),
		hasString(data, "status", path, rule{context: context, optional: true, allowed: statuses}),
	)
	if ok && data.Get("slug").GetStr() == "hello-world" && data.Has("status") {
		if status := data.Get("status").GetStr(); status != "active" {
			return fail(fmt.Sprintf("The hello-world Practice Exercise has a `status` of %s, but for that "+
				"exercise, either the value must be `active` or the key/value pair must be omitted "+
				"(which implies `active`)", q(status)), path, "")
		}
	}
	return ok
}

func hasValidExercises(data *jsonv.Node, path string) bool {
	const k = "exercises"
	if !hasObject(data, k, path, rule{}) {
		return false
	}
	ex := data.Get(k)
	return allTrue(
		hasArrayOf(ex, "concept", path, isValidConceptExercise, rule{context: k, optional: true, emptyOK: true}),
		hasArrayOf(ex, "practice", path, isValidPracticeExercise, rule{context: k, emptyOK: true}),
		hasArrayOfStrings(ex, "foregone", path, rule{context: k, optional: true, kebab: true, uniqueValues: true}),
	)
}

func isValidConcept(data *jsonv.Node, context, path string) bool {
	if !isObject(data, context, path, rule{}) {
		return false
	}
	return allTrue(
		hasString(data, "uuid", path, rule{context: context, uuid: true}),
		hasString(data, "slug", path, rule{context: context, maxChars: 255, kebab: true}),
		hasString(data, "name", path, rule{context: context, maxChars: 255}),
		hasValidAnalyzerTags(data, path),
	)
}

var keyFeatureIcons = []string{"community", "concurrency", "cross-platform", "documentation",
	"dynamically-typed", "easy", "embeddable", "evolving", "expressive", "extensible", "fast",
	"fun", "functional", "garbage-collected", "general-purpose", "homoiconic", "immutable",
	"interactive", "interop", "multi-paradigm", "portable", "powerful", "productive", "safe",
	"scientific", "small", "stable", "statically-typed", "tooling", "web", "widely-used"}

const (
	keyFeaturesURL = "https://exercism.org/docs/building/tracks/config-json#h-key-features"

	iconAnnotation = "A key feature's `icon` is shown for the feature when presented on the website.\n" +
		"The icon must be chosen from our list of supported icons:\n" +
		"https://exercism.org/docs/building/tracks/icons#h-key-feature-icons\n" +
		"You can choose any icon that you think fits, regardless of its name.\n\n" +
		"For more information on key features see:\n" + keyFeaturesURL

	titleAnnotation = "A key feature's `title` is a concise header for the key feature.\n" +
		"As little technical jargon as possible should be used.\n" +
		"Its length must be <= 25 and Markdown is not supported.\n\n" +
		"For more information on key features see:\n" + keyFeaturesURL

	contentAnnotation = "A key feature's `content` is a description of the key feature.\n" +
		"Its length must be <= 100 and Markdown is not supported.\n\n" +
		"For more information on key features see:\n" + keyFeaturesURL

	keyFeaturesAnnotation = "The key features succinctly describe the most important features\n" +
		"of the language to promote the language to potential students.\n" +
		"Exactly 6 key features must be specified.\n\n" +
		"For more information on key features see:\n" + keyFeaturesURL

	tagsAnnotation = "Tracks are annotated with tags to allow searching for tracks with certain tags.\n" +
		"Tags must be chosen from our list of supported tags.\n" +
		"Tags should be selected based on the general usage of their language.\n" +
		"For more information on tags and the list of supported tags see:\n" +
		"https://exercism.org/docs/building/tracks/config-json#h-tags"
)

func isValidKeyFeature(data *jsonv.Node, context, path string) bool {
	if !isObject(data, context, path, rule{}) {
		return false
	}
	return allTrue(
		hasString(data, "icon", path, rule{context: context, allowed: keyFeatureIcons, annotation: iconAnnotation}),
		hasString(data, "title", path, rule{context: context, maxChars: 25, annotation: titleAnnotation}),
		hasString(data, "content", path, rule{context: context, maxChars: 100, annotation: contentAnnotation}),
	)
}

var trackTags = []string{"paradigm/array", "paradigm/declarative", "paradigm/functional",
	"paradigm/imperative", "paradigm/logic", "paradigm/object_oriented", "paradigm/procedural",
	"paradigm/stack_oriented", "typing/static", "typing/dynamic", "typing/strong", "typing/weak",
	"typing/gradual", "execution_mode/compiled", "execution_mode/interpreted", "platform/windows",
	"platform/mac", "platform/linux", "platform/ios", "platform/android", "platform/web",
	"runtime/standalone_executable", "runtime/language_specific", "runtime/clr", "runtime/jvm",
	"runtime/beam", "runtime/wasmtime", "used_for/artificial_intelligence", "used_for/backends",
	"used_for/cross_platform_development", "used_for/embedded_systems",
	"used_for/financial_systems", "used_for/frontends", "used_for/games", "used_for/guis",
	"used_for/mobile", "used_for/robotics", "used_for/scientific_calculations",
	"used_for/scripts", "used_for/web_development"}

// satisfiesFirstPass checks the keys and types in the track config.json, so
// that it can then be decoded into a TrackConfig.
func satisfiesFirstPass(data *jsonv.Node, path string) bool {
	if !isObject(data, jsonRoot, path, rule{}) {
		return false
	}
	return allTrue(
		hasString(data, "language", path, rule{maxChars: 255}),
		hasString(data, "slug", path, rule{maxChars: 255, kebab: true}),
		hasBoolean(data, "active", path, rule{}),
		hasString(data, "blurb", path, rule{maxChars: 400}),
		hasInteger(data, "version", path, rule{min: 3, max: 3}),
		hasValidStatus(data, path),
		hasValidOnlineEditor(data, path),
		hasValidFilePatterns(data, path),
		hasValidTestRunner(data, path),
		hasValidExercises(data, path),
		hasArrayOf(data, "concepts", path, isValidConcept, rule{optional: true, emptyOK: true}),
		hasArrayOf(data, "key_features", path, isValidKeyFeature,
			rule{optional: true, exactLen: 6, annotation: keyFeaturesAnnotation}),
		hasArrayOfStrings(data, "tags", path, rule{allowed: trackTags, uniqueValues: true, annotation: tagsAnnotation}),
	)
}

func sorted(set map[string]bool) []string {
	list := make([]string, 0, len(set))
	for k := range set {
		list = append(list, k)
	}
	sort.Strings(list)
	return list
}

// orderedSet is a set that remembers the order in which values were added.
type orderedSet struct {
	list []string
	has  map[string]bool
}

func (s *orderedSet) add(v string) {
	if s.has == nil {
		s.has = map[string]bool{}
	}
	if !s.has[v] {
		s.has[v] = true
		s.list = append(s.list, v)
	}
}

// checker holds the result of the second pass over the track config.
type checker struct {
	path string
	ok   bool
}

func (c *checker) fail(msg string) { c.ok = fail(msg, c.path, "") }

func (c *checker) checkPractices(practice []config.PracticeExercise, conceptSlugs map[string]bool) {
	counts := map[string]int{}
	var notConcepts orderedSet
	for _, e := range practice {
		for _, p := range e.Practices {
			counts[p]++
			if !conceptSlugs[p] {
				notConcepts.add(p)
			}
		}
	}
	if len(notConcepts.list) > 0 {
		ui.Warn("The following concepts exist in the `practices` array of a Practice Exercise in "+
			q(c.path)+", but do not exist in the top-level `concepts` array", strings.Join(notConcepts.list, "\n"))
	}
	for _, concept := range sortedKeys(counts) {
		if n := counts[concept]; n > 10 {
			ui.Warn(fmt.Sprintf("The Concept %s appears %d times in the `practices` arrays of user-facing "+
				"Practice Exercises, but can only appear at most 10 times", q(concept), n)+":", c.path)
		}
	}
}

func sortedKeys(m map[string]int) []string {
	keys := make([]string, 0, len(m))
	for k := range m {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	return keys
}

// checkExerciseConcepts checks the `concepts` of each visible Concept
// Exercise, and returns every concept taught.
func (c *checker) checkExerciseConcepts(concept []config.ConceptExercise, conceptSlugs map[string]bool) map[string]bool {
	taught := map[string]bool{}
	for _, e := range concept {
		if !e.Status.Visible() {
			continue
		}
		for _, t := range e.Concepts {
			if taught[t] {
				c.fail(fmt.Sprintf("The Concept Exercise %s has %s in its `concepts`, but that concept "+
					"appears in the `concepts` of another Concept Exercise", q(e.Slug), q(t)))
			}
			taught[t] = true
			if !conceptSlugs[t] {
				c.fail(fmt.Sprintf("The Concept Exercise %s has %s in its `concepts`, which is not a "+
					"`slug` in the top-level `concepts` array", q(e.Slug), q(t)))
			}
		}
	}
	return taught
}

func (c *checker) checkConceptPrerequisites(concept []config.ConceptExercise, conceptSlugs, taught map[string]bool) {
	prereqsByConcept := map[string][]string{}
	for _, e := range concept {
		if !e.Status.Visible() {
			continue
		}
		for _, t := range e.Concepts {
			if _, ok := prereqsByConcept[t]; !ok {
				prereqsByConcept[t] = []string{}
			}
		}
		for _, p := range e.Prerequisites {
			for _, t := range e.Concepts {
				prereqsByConcept[t] = append(prereqsByConcept[t], p)
			}
			if slices.Contains(e.Concepts, p) {
				c.fail(fmt.Sprintf("The Concept Exercise %s has %s in both its `prerequisites` and its `concepts`", q(e.Slug), q(p)))
			} else if !taught[p] {
				c.fail(fmt.Sprintf("The Concept Exercise %s has %s in its `prerequisites`, which is not in the "+
					"`concepts` array of any other user-facing Concept Exercise", q(e.Slug), q(p)))
			}
			if !conceptSlugs[p] {
				c.fail(fmt.Sprintf("The Concept Exercise %s has %s in its `prerequisites`, which is not a "+
					"`slug` in the top-level `concepts` array", q(e.Slug), q(p)))
			}
		}
	}
	// Check for cycles. An exercise in a cycle could never be unlocked.
	for _, e := range concept {
		if !e.Status.Visible() {
			continue
		}
		hadCycle := false
		for _, t := range e.Concepts {
			c.checkForCycle(prereqsByConcept, t, nil, e.Slug, &hadCycle)
		}
	}
}

func (c *checker) checkForCycle(prereqs map[string][]string, concept string, chain []string, slug string, hadCycle *bool) {
	if *hadCycle {
		return
	}
	updated := append(slices.Clone(chain), concept)
	if slices.Contains(chain, concept) {
		msg := fmt.Sprintf("%s depends on %s", q(updated[0]), q(updated[1]))
		for i := 1; i < len(chain); i++ {
			msg += ", which depends on " + q(updated[i+1])
		}
		c.fail(fmt.Sprintf("The Concept Exercise %s has a cycle in its `prerequisites`: %s forming a cycle", q(slug), msg))
		*hadCycle = true
		return
	}
	for _, p := range prereqs[concept] {
		c.checkForCycle(prereqs, p, updated, slug, hadCycle)
	}
}

func (c *checker) checkPracticePrerequisites(practice []config.PracticeExercise, conceptSlugs, taught map[string]bool) {
	var notTaught, notConcepts orderedSet
	for _, e := range practice {
		if !e.Status.Visible() {
			continue
		}
		for _, p := range e.Prerequisites {
			if !taught[p] {
				notTaught.add(p)
			}
			if !conceptSlugs[p] {
				notConcepts.add(p)
			}
		}
	}
	if len(notTaught.list) > 0 {
		ui.Warn("The following concepts exist in the `prerequisites` array of a Practice Exercise in "+
			q(c.path)+", but are not in the `concepts` array of any user-facing Concept Exercise",
			strings.Join(notTaught.list, "\n"))
	}
	if len(notConcepts.list) > 0 {
		ui.Warn("The following concepts exist in the `prerequisites` array of a Practice Exercise in "+
			q(c.path)+", but do not exist in the top-level `concepts` array", strings.Join(notConcepts.list, "\n"))
	}
}

func statusMsg(kind, slug string, status config.Status, problem string) string {
	var s string
	switch status {
	case config.StatusMissing:
		s = "is user-facing (because a missing `status` key implies `active`)"
	case config.StatusDeprecated:
		s = "has a `status` of `deprecated`"
	default:
		s = "is user-facing (because its `status` key has the value " + q(status.String()) + ")"
	}
	return fmt.Sprintf("The %s %s %s, but has %s", kind, q(slug), s, problem)
}

// checkConceptLists checks the `concepts` and `prerequisites` of each
// Concept Exercise.
func (c *checker) checkConceptLists(concept []config.ConceptExercise) {
	var emptyPrereqs []string
	for _, e := range concept {
		switch {
		case e.Status.Visible():
			if len(e.Concepts) == 0 {
				c.fail(statusMsg("Concept Exercise", e.Slug, e.Status, "an empty array of `concepts`"))
			}
			if len(e.Prerequisites) == 0 {
				emptyPrereqs = append(emptyPrereqs, e.Slug)
			}
		case e.Status == config.StatusDeprecated:
			if len(e.Concepts) > 0 {
				c.fail(statusMsg("Concept Exercise", e.Slug, e.Status, "a non-empty array of `concepts`"))
			}
			if len(e.Prerequisites) > 0 {
				c.fail(statusMsg("Concept Exercise", e.Slug, e.Status, "a non-empty array of `prerequisites`"))
			}
		}
	}
	if len(emptyPrereqs) >= 2 {
		var quoted []string
		for _, s := range emptyPrereqs {
			quoted = append(quoted, q(s))
		}
		c.fail("The Concept Exercises " + strings.Join(quoted, ", ") + " each have an empty array of " +
			"`prerequisites`, but only one Concept Exercise is allowed to have that")
	}
}

// checkPracticeLists checks the `practices` and `prerequisites` of each
// Practice Exercise.
func (c *checker) checkPracticeLists(practice []config.PracticeExercise) {
	for _, e := range practice {
		switch {
		case e.Status.Visible():
			if e.Slug == "hello-world" && len(e.Prerequisites) > 0 {
				c.fail("The Practice Exercise `hello-world` must have an empty array of `prerequisites`")
			}
		case e.Status == config.StatusDeprecated:
			if len(e.Practices) > 0 {
				c.fail(statusMsg("Practice Exercise", e.Slug, e.Status, "a non-empty array of `practices`"))
			}
			if len(e.Prerequisites) > 0 {
				c.fail(statusMsg("Practice Exercise", e.Slug, e.Status, "a non-empty array of `prerequisites`"))
			}
		}
	}
}

func (c *checker) checkSlugsAndForegone(ex *config.Exercises) {
	conceptSlugs, practiceSlugs := map[string]bool{}, map[string]bool{}
	for _, e := range ex.Concept {
		if conceptSlugs[e.Slug] {
			c.fail("There is more than one Concept Exercise with the slug " + q(e.Slug))
		}
		conceptSlugs[e.Slug] = true
	}
	for _, e := range ex.Practice {
		if practiceSlugs[e.Slug] {
			c.fail("There is more than one Practice Exercise with the slug " + q(e.Slug))
		}
		practiceSlugs[e.Slug] = true
	}
	for _, slug := range sorted(conceptSlugs) {
		if practiceSlugs[slug] {
			c.fail(fmt.Sprintf("The slug %s is used for both a Concept Exercise and a Practice Exercise, "+
				"but must only appear once on the track", q(slug)))
		}
	}
	if !practiceSlugs["hello-world"] {
		c.fail("There must be a Practice Exercise with the slug `hello-world`")
	}
	for _, slug := range ex.Foregone {
		if conceptSlugs[slug] || practiceSlugs[slug] {
			c.fail(fmt.Sprintf("The `exercises.foregone` array contains the slug %s, but there is an "+
				"implemented exercise with that slug", q(slug)))
		}
	}
}

func (c *checker) checkFilePatternsOverlap(f *config.FilePatterns, trackSlug string) {
	patterns := map[string][]string{"solution": f.Solution, "test": f.Test, "exemplar": f.Exemplar,
		"example": f.Example, "editor": f.Editor, "invalidator": f.Invalidator}
	pairs := [][2]string{{"solution", "test"}, {"solution", "example"}, {"solution", "exemplar"},
		{"solution", "editor"}, {"solution", "invalidator"}, {"test", "example"}, {"test", "exemplar"},
		{"test", "editor"}, {"test", "invalidator"}, {"editor", "example"}, {"editor", "exemplar"},
		{"editor", "invalidator"}, {"invalidator", "example"}, {"invalidator", "exemplar"}}
	for _, p := range pairs {
		// These tracks put the solution and tests in one file.
		if p == [2]string{"solution", "test"} && (trackSlug == "d" || trackSlug == "plsql") {
			continue
		}
		both := map[string]bool{}
		for _, x := range patterns[p[0]] {
			if slices.Contains(patterns[p[1]], x) {
				both[x] = true
			}
		}
		for _, x := range sorted(both) {
			c.fail(fmt.Sprintf("The values in the `files.%s` and `files.%s` keys must not overlap, "+
				"but the %s value appears in both", p[0], p[1], q(x)))
		}
	}
}

// satisfiesSecondPass decodes the track config and checks how its values
// relate to each other.
func satisfiesSecondPass(data, path string) bool {
	t := config.ParseTrackConfig(data)
	c := &checker{path: path, ok: true}
	ex := &t.Exercises
	conceptSlugs := map[string]bool{}
	for _, con := range t.Concepts {
		conceptSlugs[con.Slug] = true
	}
	c.checkPractices(ex.Practice, conceptSlugs)
	taught := c.checkExerciseConcepts(ex.Concept, conceptSlugs)
	c.checkConceptPrerequisites(ex.Concept, conceptSlugs, taught)
	c.checkPracticePrerequisites(ex.Practice, conceptSlugs, taught)
	c.checkConceptLists(ex.Concept)
	c.checkPracticeLists(ex.Practice)
	c.checkSlugsAndForegone(ex)
	c.checkFilePatternsOverlap(&t.Files, t.Slug)
	return c.ok
}

// slugsIn returns the non-empty string `slug` values of the objects in list.
func slugsIn(list *jsonv.Node) map[string]bool {
	slugs := map[string]bool{}
	if list == nil || list.Kind != jsonv.Array {
		return slugs
	}
	for _, e := range list.Elems {
		if s := e.Get("slug"); s != nil && s.Kind == jsonv.String && s.Str != "" {
			slugs[s.Str] = true
		}
	}
	return slugs
}

func dirNames(dir string) map[string]bool {
	names := map[string]bool{}
	for _, d := range paths.Subdirs(dir) {
		names[filepath.Base(d)] = true
	}
	return names
}

func minus(a, b map[string]bool) []string {
	var result []string
	for k := range a {
		if !b[k] {
			result = append(result, k)
		}
	}
	sort.Strings(result)
	return result
}

// checkDirsMatchConfig checks that each exercise and concept in the track
// config has a directory, and each directory has an entry in the config.
func checkDirsMatchConfig(trackDir string, data *jsonv.Node, ok *bool, path string) {
	for _, kind := range []string{"concept", "practice"} {
		slugs := slugsIn(data.Get("exercises").Get(kind))
		dir := paths.Join(trackDir, "exercises", kind)
		dirs := dirNames(dir)
		for _, slug := range minus(dirs, slugs) {
			*ok = fail(fmt.Sprintf("%s contains a directory named %s, which is not a `slug` in the array of "+
				"%s exercises. Please add the exercise to that array. If the exercise is not ready to be "+
				"shown on the website, please set its `status` value to \"wip\"", q(dir), q(slug), kind), path, "")
		}
		for _, slug := range minus(slugs, dirs) {
			*ok = fail(fmt.Sprintf("The %s %s exercise is missing its required files. Please create the %s "+
				"directory with its required files", q(slug), kind, q(paths.Join(dir, slug))), path, "")
		}
	}

	slugs := slugsIn(data.Get("concepts"))
	dir := paths.Join(trackDir, "concepts")
	dirs := dirNames(dir)
	for _, slug := range minus(dirs, slugs) {
		*ok = fail(fmt.Sprintf("%s contains a directory named %s, which is not a `slug` in the concepts array. "+
			"Please add the concept to that array", q(dir), q(slug)), path, "")
	}
	for _, slug := range minus(slugs, dirs) {
		*ok = fail(fmt.Sprintf("The %s concept is missing its required files. Please create the %s "+
			"directory with its required files", q(slug), q(paths.Join(dir, slug))), path, "")
	}
}

func isTrackConfigValid(trackDir string) bool {
	ok := true
	path := paths.Join(trackDir, "config.json")
	data := parseJSONFile(path, &ok, false)
	if data != nil && !satisfiesFirstPass(data, path) {
		ok = false
	}
	// Do the second pass only if every earlier check passed.
	if ok {
		contents, _ := os.ReadFile(path)
		ok = satisfiesSecondPass(string(contents), path)
	}
	if data != nil {
		checkDirsMatchConfig(trackDir, data, &ok, path)
	}
	return ok
}
