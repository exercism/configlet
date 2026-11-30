package main

import (
	"os"
	"path/filepath"
	"testing"
)

func TestGenerate(t *testing.T) {
	trackDir := filepath.Join(reposDir, "elixir")
	setupRepo(t, "elixir", trackDir, "91ccf91940f32aff3726c772695b2de167d8192a") // 2022-06-12
	generate := "-t " + trackDir + " generate --update --yes"
	introPath := filepath.Join("exercises", "concept", "bird-count", ".docs", "introduction.md")
	intro := filepath.Join(trackDir, introPath)

	// prepare writes an introduction.md.tpl file for the bird-count exercise.
	prepare := func(placeholder string, removeIntro bool) {
		os.WriteFile(intro+".tpl", []byte("# Introduction\n\n"+placeholder+"\n"), 0o644)
		if removeIntro {
			os.Remove(intro)
		}
	}
	defer os.Remove(intro + ".tpl")

	t.Run("no .md.tpl files", func(t *testing.T) {
		expect(t, 0, generate, "Every introduction file is up-to-date!\n")
		expectNoDiff(t, trackDir)
	})

	t.Run("placeholder for a concept that doesn't exist", func(t *testing.T) {
		prepare("%{concept:not-a-real-concept-slug}", false)
		expectCode(t, 1, generate, "")
		expectNoDiff(t, trackDir)
	})

	t.Run("valid placeholder, without spaces", func(t *testing.T) {
		prepare("%{concept:recursion}", true)
		expect(t, 0, generate, lines("Missing: "+introPath, "Generated 1 file"))
		expectNoDiff(t, trackDir)
	})

	t.Run("valid placeholder, with spaces", func(t *testing.T) {
		prepare("%{ concept : recursion }", true)
		expect(t, 0, generate, lines("Missing: "+introPath, "Generated 1 file"))
		expectNoDiff(t, trackDir)
	})

	t.Run("valid placeholder, with spaces, for an existing introduction", func(t *testing.T) {
		prepare("%{ concept : atoms }", false)
		expect(t, 0, generate, lines("Outdated: "+introPath, "Generated 1 file"))
		expectDiffThenRestore(t, trackDir, lines(
			"--- exercises/concept/bird-count/.docs/introduction.md",
			"+++ exercises/concept/bird-count/.docs/introduction.md",
			"-## Recursion",
			"+## Atoms",
			"-Recursive functions are functions that call themselves.",
			"-",
			"-A recursive function needs to have at least one _base case_ and at least one _recursive case_.",
			"-",
			"-A _base case_ returns a value without calling the function again. A _recursive case_ calls the function again, modifying the input so that it will at some point match the base case.",
			"-",
			"-Very often, each case is written in its own function clause.",
			"+Elixir's `atom` type represents a fixed constant. An atom's value is simply its own name. This gives us a type-safe way to interact with data. Atoms can be defined as follows:",
			"-# base case",
			"-def count([]), do: 0",
			"-",
			"-# recursive case",
			"-def count([_head | tail]), do: 1 + count(tail)",
			"+# All atoms are preceded with a ':' then follow with alphanumeric snake-cased characters",
			"+variable = :an_atom",
			"+",
			"+_Atoms_ are internally represented by an integer in a lookup table, which are set automatically. It is not possible to change this internal value.",
		), introPath)
	})
}
