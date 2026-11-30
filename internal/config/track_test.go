package config

import "testing"

func TestIsKebabCase(t *testing.T) {
	invalid := []string{
		// Short strings
		"", " ", "-", "_", "--", "---", "a ", " a", "a-", "-a", "--a", "a--", "-a-", "a--b",
		// Characters not in [a-z0-9]
		"&", "&str", "hello!",
		// Dashes in the wrong places
		"hello-world-", "-hello-world", "-hello-world-", "hello--world", "hello---world",
		// Spaces
		"hello world", "hello World", "Hello world", "Hello World", "HELLO WORLD",
		// Underscores
		"hello_world", "hello_World", "Hello_world", "Hello_World", "HELLO_WORLD",
		// Uppercase, with a dash
		"hello-World", "Hello-world", "Hello-World", "HELLO-WORLD",
		// Uppercase, without a separator
		"helloWorld", "Helloworld", "HelloWorld", "HELLOWORLD",
	}
	for _, s := range invalid {
		if IsKebabCase(s) {
			t.Errorf("IsKebabCase(%q) = true, want false", s)
		}
	}
	valid := []string{"a", "1", "123", "123-456", "hello-123", "123-hello", "hello", "hello-world",
		"hello-world-hello", "hello-world-hello-world"}
	for _, s := range valid {
		if !IsKebabCase(s) {
			t.Errorf("IsKebabCase(%q) = false, want true", s)
		}
	}
}
