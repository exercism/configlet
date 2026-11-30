package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const (
	syncHeader             = "Checking exercises..."
	footerUnsyncedDocs     = "[warn] some exercises have unsynced docs"
	footerUnsyncedMetadata = "[warn] some exercises have unsynced metadata"
	footerUnsyncedTests    = "[warn] some exercises are missing test cases"
	footerSyncedFilepaths  = "Every exercise has up-to-date filepaths!"
	footerSyncedMetadata   = "Every exercise has up-to-date metadata!"
	footerSyncedTests      = "Every exercise has up-to-date tests!"
	bodyUnsyncedDocs       = "[warn] docs: instructions unsynced: hamming\n[warn] docs: instructions unsynced: yacht"
	bodyUnsyncedMetadata   = `[warn] metadata: unsynced: acronym
[warn] metadata: unsynced: armstrong-numbers
[warn] metadata: unsynced: collatz-conjecture
[warn] metadata: unsynced: darts
[warn] metadata: unsynced: grade-school
[warn] metadata: unsynced: hello-world
[warn] metadata: unsynced: high-scores
[warn] metadata: unsynced: resistor-color
[warn] metadata: unsynced: reverse-string
[warn] metadata: unsynced: scale-generator
[warn] metadata: unsynced: twelve-days
[warn] metadata: unsynced: two-fer
[warn] metadata: unsynced: yacht`
)

var testsTomlHeaderDiff = lines(
	"-# This is an auto-generated file. Regular comments will be removed when this",
	"-# file is regenerated. Regenerating will not touch any manually added keys,",
	`-# so comments can be added in a "comment" key.`,
	"+# This is an auto-generated file.",
	"+#",
	"+# Regenerating this file via `configlet sync` will:",
	"+# - Recreate every `description` key/value pair",
	"+# - Recreate every `reimplements` key/value pair, where they exist in problem-specifications",
	"+# - Remove any `include = true` key/value pair (an omitted `include` key implies inclusion)",
	"+# - Preserve any other key/value pair",
	"+#",
	"+# As user-added comments (using the # character) will be removed when this file",
	"+# is regenerated, comments can be added via a `comment` key.")

func TestSync(t *testing.T) {
	setupProbSpecs(t, "daf620d47ed905409564dec5fa9610664e294bde") // 2021-06-18
	trackDir := filepath.Join(reposDir, "nim")
	setupRepo(t, "nim", trackDir, "736245965db724cafc5ec8e9dcae83c850b7c5a8") // 2021-10-22

	base := "-t " + trackDir + " sync"
	offline := base + " -o"
	update := offline + " --update"
	updateTests := update + " --tests"

	t.Run("track config not found", func(t *testing.T) {
		expect(t, 1, "-t my_missing_directory sync -o",
			"Error: cannot open: "+filepath.Join("my_missing_directory", "config.json")+"\n")
	})

	t.Run("exercise that does not exist", func(t *testing.T) {
		expect(t, 1, offline+" -e foo --docs", "The `-e, --exercise` option was used to specify an exercise slug, "+
			"but `foo` is not an slug in the track config:\n"+filepath.Join(trackDir, "config.json")+"\n")
	})

	t.Run("--tests without a value, followed by another option", func(t *testing.T) {
		expect(t, 0, offline+" --tests -e bob", lines(syncHeader, "The `bob` exercise has up-to-date tests!"))
	})

	t.Run("up-to-date exercise", func(t *testing.T) {
		for _, c := range []struct{ args, want string }{
			{"-e bob --docs", "The `bob` exercise has up-to-date docs!\n"},
			{"-e bob --filepaths", "The `bob` exercise has up-to-date filepaths!\n"},
			{"-e bob --metadata", "The `bob` exercise has up-to-date metadata!\n"},
			{"-e bob --tests", "The `bob` exercise has up-to-date tests!\n"},
			{"-e bob --metadata --tests", "The `bob` exercise has up-to-date metadata!\nThe `bob` exercise has up-to-date tests!\n"},
			{"-e bob", "The `bob` exercise has up-to-date docs, filepaths, metadata, and tests!\n"},
		} {
			expect(t, 0, offline+" "+c.args, syncHeader+"\n"+c.want)
		}
	})

	t.Run("up-to-date scope with every exercise", func(t *testing.T) {
		expect(t, 0, offline+" --filepaths", lines(syncHeader, footerSyncedFilepaths))
	})

	t.Run("exercise renamed using problem_specifications_slug", func(t *testing.T) {
		configPath := filepath.Join(trackDir, "config.json")
		original := filepath.Join(trackDir, "exercises", "practice", "hamming")
		renamed := filepath.Join(trackDir, "exercises", "practice", "hamming-distance")
		originalConfig, _ := os.ReadFile(configPath)
		const slugLine = `"slug": "hamming",`
		if !strings.Contains(string(originalConfig), slugLine) {
			t.Fatal("the track config lacks the hamming slug")
		}
		writeSlugLine := func(line string) {
			os.WriteFile(configPath, []byte(strings.Replace(string(originalConfig), slugLine, line, 1)), 0o644)
		}
		os.RemoveAll(renamed)
		os.Rename(original, renamed)
		defer func() {
			os.Rename(renamed, original)
			git(t, "-C", trackDir, "restore", configPath)
		}()
		args := offline + " -e hamming-distance --docs --metadata --tests"

		writeSlugLine(`"slug": "hamming-distance",`)
		expect(t, 0, args, lines(syncHeader,
			"The `hamming-distance` exercise has up-to-date docs!",
			"The `hamming-distance` exercise has up-to-date metadata!",
			"The `hamming-distance` exercise has up-to-date tests!"))

		writeSlugLine(`"slug": "hamming-distance", "problem_specifications_slug": "hamming",`)
		expect(t, 1, args, syncHeader+`
[warn] docs: instructions unsynced: hamming-distance
[warn] hamming-distance: missing 6 test cases
       - disallow first strand longer (b9228bb1-465f-4141-b40f-1f99812de5a8)
       - disallow second strand longer (dab38838-26bb-4fff-acbe-3b0a9bfeba2d)
       - disallow left empty strand (db92e77e-7c72-499d-8fe6-9354d2bfd504)
       - disallow empty first strand (b764d47c-83ff-4de2-ab10-6cfe4b15c0f3)
       - disallow right empty strand (920cd6e3-18f4-4143-b6b8-74270bb8f8a3)
       - disallow empty second strand (9ab9262f-3521-4191-81f5-0ed184a5aa89)
`+footerUnsyncedDocs+"\n"+footerUnsyncedTests+"\n")
	})

	isogram := lines(syncHeader,
		"[warn] isogram: missing 1 test case",
		"       - word with duplicated character and with two hyphens (0d0b8644-0a1e-4a31-a432-2b3ee270d847)",
		footerUnsyncedTests)

	t.Run("unsynced scope for one exercise", func(t *testing.T) {
		expect(t, 1, offline+" -e yacht --docs", lines(syncHeader, "[warn] docs: instructions unsynced: yacht", footerUnsyncedDocs))
		expect(t, 1, offline+" -e darts --metadata", lines(syncHeader, "[warn] metadata: unsynced: darts", footerUnsyncedMetadata))
		expect(t, 1, offline+" -e isogram --tests", isogram)
		// When given several exercises, configlet acts on only the last.
		expect(t, 1, offline+" -e grade-school -e isogram --tests", isogram)
		expect(t, 1, offline+" -e isogram", isogram)
	})

	t.Run("multiple unsynced scopes for one exercise", func(t *testing.T) {
		want := lines(syncHeader, "[warn] docs: instructions unsynced: yacht", "[warn] metadata: unsynced: yacht",
			footerUnsyncedDocs, footerUnsyncedMetadata)
		expect(t, 1, offline+" -e yacht --docs --metadata", want)
		expect(t, 1, offline+" -e yacht", want)
	})

	docsMetadataTests := lines(syncHeader, bodyUnsyncedDocs, bodyUnsyncedMetadata, bodyUnsyncedTests,
		footerUnsyncedDocs, footerUnsyncedMetadata, footerUnsyncedTests)

	t.Run("unsynced scope with every exercise", func(t *testing.T) {
		expect(t, 1, offline+" --docs", lines(syncHeader, bodyUnsyncedDocs, footerUnsyncedDocs))
		expect(t, 1, offline+" --metadata", lines(syncHeader, bodyUnsyncedMetadata, footerUnsyncedMetadata))
		expect(t, 1, offline+" --tests", lines(syncHeader, bodyUnsyncedTests, footerUnsyncedTests))
		expect(t, 1, offline+" --docs --metadata --tests", docsMetadataTests)
		expect(t, 1, offline, docsMetadataTests)
	})

	t.Run("--update --metadata, without --yes, for an up-to-date exercise", func(t *testing.T) {
		expectCode(t, 1, update+" --metadata -e bob", "")
		expectNoDiff(t, trackDir)
	})

	t.Run("--update --metadata --yes, for an up-to-date exercise", func(t *testing.T) {
		expect(t, 0, update+" --metadata -e bob --yes", lines(syncHeader, "The `bob` exercise has up-to-date metadata!"))
		expectNoDiff(t, trackDir)
	})

	t.Run("--update --metadata, for a missing, empty or unsynced .meta/config.json", func(t *testing.T) {
		const wantDiff = `--- exercises/practice/diffie-hellman/.meta/config.json
+++ exercises/practice/diffie-hellman/.meta/config.json
-  "blurb": "Diffie-Hellman key exchange.",
-  "authors": [
-    "ee7"
-  ],
-  "contributors": [],
+  "authors": [],
-    "solution": [
-      "diffie_hellman.nim"
-    ],
-    "test": [
-      "test_diffie_hellman.nim"
-    ],
-    "example": [
-      ".meta/example.nim"
-    ]
+    "solution": [],
+    "test": [],
+    "example": []
+  "blurb": "Diffie-Hellman key exchange.",
`
		configPath := filepath.Join("exercises", "practice", "diffie-hellman", ".meta", "config.json")
		configPathAbs := filepath.Join(trackDir, configPath)
		args := update + " --metadata --yes -e diffie-hellman"

		os.RemoveAll(filepath.Dir(configPathAbs))
		expect(t, 0, args, lines(syncHeader, "[warn] metadata: missing .meta directory: diffie-hellman",
			"Updated the metadata for 1 Practice Exercise", "The `diffie-hellman` exercise has up-to-date metadata!"))
		git(t, "-C", trackDir, "restore", filepath.Join(filepath.Dir(configPath), "example.nim"))
		git(t, "-C", trackDir, "restore", filepath.Join(filepath.Dir(configPath), "tests.toml"))
		expectDiffThenRestore(t, trackDir, wantDiff, configPath)

		os.Remove(configPathAbs)
		expect(t, 0, args, lines(syncHeader, "[warn] metadata: missing .meta/config.json file: diffie-hellman",
			"Updated the metadata for 1 Practice Exercise", "The `diffie-hellman` exercise has up-to-date metadata!"))
		expectDiffThenRestore(t, trackDir, wantDiff, configPath)

		// The `blurb`, `source`, and `source_url` are added again.
		for _, contents := range []string{"", "{}", `{"blurb": ""}`, `{"blurb": "", "source": "", "source_url": ""}`} {
			os.WriteFile(configPathAbs, []byte(contents), 0o644)
			expect(t, 0, args, lines(syncHeader, "[warn] metadata: unsynced: diffie-hellman",
				"Updated the metadata for 1 Practice Exercise", "The `diffie-hellman` exercise has up-to-date metadata!"))
			expectDiffThenRestore(t, trackDir, wantDiff, configPath)
		}
	})

	t.Run("--update --metadata, for an unsynced exercise", func(t *testing.T) {
		expect(t, 0, update+" --metadata --yes -e darts", lines(syncHeader, "[warn] metadata: unsynced: darts",
			"Updated the metadata for 1 Practice Exercise", "The `darts` exercise has up-to-date metadata!"))
		expectDiffThenRestore(t, trackDir, `--- exercises/practice/darts/.meta/config.json
+++ exercises/practice/darts/.meta/config.json
-  "blurb": "Write a function that returns the earned points in a single toss of a Darts game",
+  "blurb": "Write a function that returns the earned points in a single toss of a Darts game.",
`, filepath.Join("exercises", "practice", "darts", ".meta", "config.json"))
	})

	t.Run("--update --metadata, for every exercise", func(t *testing.T) {
		expect(t, 0, update+" --metadata --yes", lines(syncHeader, bodyUnsyncedMetadata,
			"Updated the metadata for 13 Practice Exercises", footerSyncedMetadata))
		expectDiffThenRestore(t, trackDir, allMetadataDiff, filepath.Join("exercises", "practice", "*", ".meta", "config.json"))
	})

	t.Run("--update --tests", func(t *testing.T) {
		yesWithChoose := `'-y, --yes' was provided to non-interactively update, but tests are in
the syncing scope and the tests updating mode is 'choose'.

You can either:
- use '--tests include' or '--tests exclude' to non-interactively include/exclude
  missing tests
- or narrow the syncing scope via some combination of '--docs', '--filepaths', and
  '--metadata' (removing '--tests' if it was passed)
- or remove '-y, --yes', and update by answering prompts

If no syncing scope option is provided, configlet uses the full syncing scope.
If '--tests' is provided without an argument, configlet uses the 'choose' mode.
`
		for _, opts := range []string{"-y", "-y --docs", "-y --filepaths", "-y --metadata", "choose -y",
			"choose -y --docs", "choose -y --filepaths", "choose -y --metadata"} {
			expectContains(t, 1, updateTests+" "+opts, yesWithChoose)
			expectNoDiff(t, trackDir)
		}

		nonInteractive := `configlet ran in a non-interactive context, but interaction was required because
'--update' was passed without '--yes', and at least one of docs, filepaths, and
metadata were in the syncing scope.

You can either:
- keep using configlet non-interactively, and add the '--yes' option to perform
  changes without confirmation
- or keep using configlet non-interactively, and remove the '--update' option so
  that configlet performs no changes
- or run the same command in an interactive terminal, to update by answering
  prompts
`
		for _, opts := range []string{"", "--docs", "--filepaths", "--metadata", "--tests --docs",
			"--tests --filepaths", "--tests --metadata", "--docs --filepaths", "--docs --metadata",
			"--docs --filepaths --metadata", "--docs --filepaths --metadata --tests"} {
			expectContains(t, 1, update+" "+opts, nonInteractive)
			expectNoDiff(t, trackDir)
		}

		included := lines(syncHeader, "[info] anagram: included 1 missing test case", "The `anagram` exercise has up-to-date tests!")
		excluded := lines(syncHeader, "[info] anagram: excluded 1 missing test case", "The `anagram` exercise has up-to-date tests!")
		diffStart := "--- exercises/practice/anagram/.meta/tests.toml\n+++ exercises/practice/anagram/.meta/tests.toml\n" +
			testsTomlHeaderDiff
		diffInclude := diffStart + `+include = false
+
+[03eb9bbe-8906-4ea0-84fa-ffe711b52c8b]
+description = "detects two anagrams"
+reimplements = "b3cca662-f50a-489e-ae10-ab8290a09bdc"
`
		diffExclude := diffStart + `+[03eb9bbe-8906-4ea0-84fa-ffe711b52c8b]
+description = "detects two anagrams"
+include = false
+reimplements = "b3cca662-f50a-489e-ae10-ab8290a09bdc"
+
`
		toml := filepath.Join("exercises", "practice", "anagram", ".meta", "tests.toml")

		expect(t, 0, updateTests+" include -e anagram", included)
		expectDiffThenRestore(t, trackDir, diffInclude, toml)
		expect(t, 0, updateTests+" exclude -e anagram", excluded)
		expectDiffThenRestore(t, trackDir, diffExclude, toml)
		expect(t, 0, updateTests+" include -e anagram -y", included)
		expectDiffThenRestore(t, trackDir, diffInclude, toml)
		expect(t, 0, updateTests+" exclude -e anagram -y", excluded)
		expectDiffThenRestore(t, trackDir, diffExclude, toml)
		expectCode(t, 0, updateTests+" choose -e anagram", "y")
		expectDiffThenRestore(t, trackDir, diffInclude, toml)
		expectCode(t, 0, updateTests+" choose -e anagram", "n")
		expectDiffThenRestore(t, trackDir, diffExclude, toml)
		expectCode(t, 1, updateTests+" choose -e anagram", "s")
		expectDiffThenRestore(t, trackDir, diffStart, toml)

		expect(t, 0, updateTests+" include", lines(syncHeader,
			"[info] anagram: included 1 missing test case",
			"[info] diffie-hellman: included 1 missing test case",
			"[info] grade-school: included 1 missing test case",
			"[info] hamming: included 6 missing test cases",
			"[info] high-scores: included 2 missing test cases",
			"[info] isogram: included 1 missing test case",
			"[info] kindergarten-garden: included 8 missing test cases",
			"[info] luhn: included 1 missing test case",
			"[info] prime-factors: included 5 missing test cases",
			"[info] react: included 14 missing test cases",
			footerSyncedTests))
		if got := diffConcise(t, trackDir); got != allTestsDiff {
			t.Errorf("diff:\n%s\nwant:\n%s", got, allTestsDiff)
		}
		// Another update of the tests changes nothing.
		expect(t, 0, updateTests+" include", lines(syncHeader, footerSyncedTests))
		// Only the docs and metadata are now unsynced.
		expect(t, 1, offline, lines(syncHeader, bodyUnsyncedDocs, bodyUnsyncedMetadata,
			footerUnsyncedDocs, footerUnsyncedMetadata))
		if got := diffConcise(t, trackDir); got != allTestsDiff {
			t.Errorf("diff:\n%s\nwant:\n%s", got, allTestsDiff)
		}
	})

	// Leave the cached problem-specifications repo on main.
	git(t, "-C", psDir, "checkout", "main")

	t.Run("without --offline, pulls changes into the cached problem-specifications", func(t *testing.T) {
		git(t, "-C", psDir, "reset", "--hard", "0eda2318cb5622532e498559255c8fe141c9d07f")
		expectCode(t, 1, base, "")
		upstream := git(t, "-C", psDir, "rev-parse", "origin/main")
		if head := git(t, "-C", psDir, "rev-parse", "HEAD"); head != upstream {
			t.Errorf("HEAD is %s, want %s", head, upstream)
		}
		if main := git(t, "-C", psDir, "rev-parse", "main"); main != upstream {
			t.Errorf("main is %s, want %s", main, upstream)
		}
		// Return main to the upstream state, even if the sync failed.
		git(t, "-C", psDir, "merge", "--ff-only", "origin/main")
	})
}
