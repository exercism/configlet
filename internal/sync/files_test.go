package sync

import (
	"reflect"
	"testing"

	"github.com/exercism/configlet/internal/config"
)

func TestFillFiles(t *testing.T) {
	foo := []string{"foo"}
	patterns := &config.FilePatterns{
		Solution: []string{"lib/%{snake_slug}.ex"}, Test: []string{"test/%{snake_slug}_test.exs"},
		Example: []string{".meta/example.ex"}, Exemplar: []string{".meta/exemplar.ex"}, Editor: []string{"abc"},
	}
	for _, c := range []struct {
		kind  string
		files config.ExerciseFiles
	}{
		{"concept", config.ExerciseFiles{Solution: foo, Test: foo, Exemplar: foo, Editor: foo}},
		{"practice", config.ExerciseFiles{Solution: foo, Test: foo, Example: foo, Editor: foo}},
	} {
		f := c.files
		fillFiles(&f, c.kind, patterns, "hello-world")
		if !reflect.DeepEqual(f, c.files) {
			t.Errorf("synced %s exercise: files changed to %+v", c.kind, f)
		}
	}

	expectFilled := func(kind string, patterns *config.FilePatterns, want config.ExerciseFiles) {
		t.Helper()
		var f config.ExerciseFiles
		fillFiles(&f, kind, patterns, "hello-world")
		if !reflect.DeepEqual(f, want) {
			t.Errorf("%s exercise: got %+v, want %+v", kind, f, want)
		}
	}
	expectFilled("concept", &config.FilePatterns{
		Solution: []string{"lib/%{snake_slug}.ex"}, Test: []string{"test/%{snake_slug}_test.exs"},
		Example: []string{".meta/example.ex"}, Exemplar: []string{".meta/exemplar.ex"},
	}, config.ExerciseFiles{Solution: []string{"lib/hello_world.ex"}, Test: []string{"test/hello_world_test.exs"},
		Exemplar: []string{".meta/exemplar.ex"}})
	expectFilled("practice", &config.FilePatterns{
		Solution: []string{"Sources/%{pascal_slug}/%{pascal_slug}.swift"},
		Test:     []string{"Tests/%{pascal_slug}Tests/%{pascal_slug}Tests.swift"},
		Example:  []string{".meta/Sources/%{pascal_slug}/%{pascal_slug}Example.swift"},
		Exemplar: []string{".meta/Sources/%{pascal_slug}/%{pascal_slug}Exemplar.swift"},
	}, config.ExerciseFiles{Solution: []string{"Sources/HelloWorld/HelloWorld.swift"},
		Test:    []string{"Tests/HelloWorldTests/HelloWorldTests.swift"},
		Example: []string{".meta/Sources/HelloWorld/HelloWorldExample.swift"}})

	every := &config.FilePatterns{
		Solution: []string{"prefix/%{snake_slug}.foo"}, Test: []string{"prefix/test-%{kebab_slug}.foo"},
		Example: []string{".meta/%{camel_slug}Example.foo"}, Exemplar: []string{".meta/%{pascal_slug}Exemplar.foo"},
		Editor: []string{"%{snake_slug}.bar"},
	}
	expectFilled("concept", every, config.ExerciseFiles{Solution: []string{"prefix/hello_world.foo"},
		Test: []string{"prefix/test-hello-world.foo"}, Exemplar: []string{".meta/HelloWorldExemplar.foo"},
		Editor: []string{"hello_world.bar"}})
	expectFilled("practice", every, config.ExerciseFiles{Solution: []string{"prefix/hello_world.foo"},
		Test: []string{"prefix/test-hello-world.foo"}, Example: []string{".meta/helloWorldExample.foo"},
		Editor: []string{"hello_world.bar"}})
}

func TestSetMetadata(t *testing.T) {
	str := func(s string) *string { return &s }
	foo := []string{"foo"}
	files := config.ExerciseFiles{Solution: foo, Test: foo, Example: foo, Editor: []string{}}

	for _, c := range []struct {
		name     string
		before   config.ExerciseConfig
		metadata Metadata
		keys     []string
	}{
		{"updates blurb, source, and source_url",
			config.ExerciseConfig{Kind: "practice", Authors: foo, Contributors: &foo, Files: files},
			Metadata{Blurb: "This is a really good exercise.", Source: str("From a conversation with ee7."),
				SourceURL: str("https://example.com")},
			[]string{"blurb", "source", "source_url"}},
		{"removes a source_url that existed",
			config.ExerciseConfig{Kind: "practice", Authors: foo, Contributors: &foo, Files: files,
				Source: str("From a conversation with ee7."), SourceURL: str("https://example.com")},
			Metadata{Blurb: "This is a really good exercise.", Source: str("From a conversation with ee7.")},
			[]string{"blurb", "source"}},
	} {
		e := c.before
		SetMetadata(&e, c.metadata)
		want := c.before
		want.KeyOrder = c.keys
		want.Blurb, want.Source, want.SourceURL = c.metadata.Blurb, c.metadata.Source, c.metadata.SourceURL
		if !reflect.DeepEqual(e, want) {
			t.Errorf("%s: got %+v, want %+v", c.name, e, want)
		}
		if !metadataUpToDate(&e, c.metadata) {
			t.Errorf("%s: the metadata are not up to date", c.name)
		}
	}
}
