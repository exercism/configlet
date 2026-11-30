package generate

import "testing"

func TestAlterHeadings(t *testing.T) {
	const s = "# Heading 1\n" + `
The quick brown fox jumps over a lazy dog.

The five boxing wizards jump quickly.

## Heading 2

The quick brown fox jumps over a lazy dog.

<!--
# This line is not a heading
This line is in an HTML comment block -->

### Heading 3

The quick brown fox jumps over a lazy dog.

` + "```nim" + `
# This line is not a heading
echo "hi"
` + "```" + `

## Heading 4

The quick brown fox jumps over a lazy dog.

~~~nim
# This line is not a heading
echo "hi"
~~~
`
	const want = `The quick brown fox jumps over a lazy dog.

The five boxing wizards jump quickly.

### Heading 2

The quick brown fox jumps over a lazy dog.

<!--
# This line is not a heading
This line is in an HTML comment block -->

#### Heading 3

The quick brown fox jumps over a lazy dog.

` + "```nim" + `
# This line is not a heading
echo "hi"
` + "```" + `

### Heading 4

The quick brown fox jumps over a lazy dog.

~~~nim
# This line is not a heading
echo "hi"
~~~`
	var linkDefs []string
	if got := AlterHeadings(s, &linkDefs, ""); got != want {
		t.Errorf("AlterHeadings:\n%s\nwant:\n%s", got, want)
	}
	if got := AlterHeadings(s, &linkDefs, "Maps"); got != "## Maps\n\n"+want {
		t.Errorf("AlterHeadings with a heading:\n%s", got)
	}
	if len(linkDefs) != 0 {
		t.Errorf("linkDefs = %q, want none", linkDefs)
	}
}

func TestAlterHeadingsKeepsLinkDefinitionInBlock(t *testing.T) {
	const s = `# Heading 1

~~~~exercism/note
See the [foo docs][foo-docs] for more details.

[foo-docs]: https://example.com
~~~~
`
	const want = `~~~~exercism/note
See the [foo docs][foo-docs] for more details.

[foo-docs]: https://example.com
~~~~`
	var linkDefs []string
	if got := AlterHeadings(s, &linkDefs, ""); got != want {
		t.Errorf("AlterHeadings:\n%s\nwant:\n%s", got, want)
	}
	if len(linkDefs) != 0 {
		t.Errorf("linkDefs = %q, want none", linkDefs)
	}
}
