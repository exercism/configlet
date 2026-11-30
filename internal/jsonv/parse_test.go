package jsonv

import (
	"strings"
	"testing"
)

func TestParseValid(t *testing.T) {
	for _, s := range []string{"[]", "{}", "\n\n     {}\n\n"} {
		if _, err := Parse(s, "input"); err != nil {
			t.Errorf("Parse(%q): %v", s, err)
		}
	}
}

func TestParseInvalid(t *testing.T) {
	invalid := []string{
		// Empty
		"",
		// Fragments of valid JSON
		"[][]", "{}{}", "{}[]", "[]{}", "[] []", "{} {}", "[]\n{}",
		// A single comma
		",",
		// A comma after an opening bracket
		"[,", "[ ,", "{,", "{ ,", `{",}`, `{"a,}`, `{"a",}`, `{"a":,}`, `{"a": ,}`, "{ , ",
		// A comma in an empty array or object
		"[,]", "[, ]", "{,}", "{, }",
		// A trailing comma
		"[1,]", "[1, ]", "[1, 2,]", "[1, 2, ]", `{"a": 1,}`, `{"a": 1, "b": 2,}`,
		`{"a": [1,],}`, `{"a": [1, 2,], "b": 3}`, `{"a": [1, 2,], "b": 3,}`,
		// Comments
		"{\n  \"a\": 1,\n  \"b\": 2, // here is a line comment\n  \"c\": 3\n}",
		"{\n  \"a\": 1,\n  /* here is\n     a multi-line\n     comment */\n  \"b\": 2,\n  \"c\": 3\n}",
	}
	for _, s := range invalid {
		if _, err := Parse(s, "input"); err == nil {
			t.Errorf("Parse(%q) succeeded, want an error", s)
		}
	}
}

func TestParseErrorPosition(t *testing.T) {
	_, err := Parse("{\n  \"a\": 1,\n}", "config.json")
	want := "config.json(3, 1) Error: found trailing comma. } or key/value pair expected"
	if err == nil || err.Error() != want {
		t.Errorf("error = %v, want %s", err, want)
	}
}

func TestFormatFloat(t *testing.T) {
	for s, want := range map[string]string{"1.0": "1.0", "0.1": "0.1", "1e20": "1e+20", "1.5e-7": "0.00000015",
		"123456789012345678.0": "1.2345678901234568e+17", "92233720368547758.0": "92233720368547760.0",
		"1e-5": "0.00001", "1e16": "10000000000000000.0", "1e17": "1e+17", "-0.0": "-0.0", "2.5E+3": "2500.0",
		"5e-324": "5e-324", "-.5": "-0.5"} {
		n, err := Parse("["+s+"]", "input")
		if err != nil {
			t.Fatal(err)
		}
		if got := strings.Trim(n.String(), "[]"); got != want {
			t.Errorf("%s formats as %s, want %s", s, got, want)
		}
	}
}
