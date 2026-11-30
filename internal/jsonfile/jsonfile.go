// Package jsonfile holds the few helpers that configlet needs on top of
// encoding/json.
package jsonfile

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
)

// Unmarshal is json.Unmarshal, with the line and column in its errors.
func Unmarshal(data []byte, v any) error {
	return withPosition(data, json.Unmarshal(data, v))
}

// Parse returns data as a map[string]any, []any, string, json.Number, bool
// or nil. Lint uses json.Number to tell integers from other numbers.
func Parse(data []byte) (any, error) {
	// Unmarshal checks the whole of data, and Decode can keep json.Numbers.
	if err := Unmarshal(data, new(json.RawMessage)); err != nil {
		return nil, err
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.UseNumber()
	var v any
	err := dec.Decode(&v)
	return v, err
}

// withPosition adds the line and column, because encoding/json gives only
// a byte offset.
func withPosition(data []byte, err error) error {
	var syntaxErr *json.SyntaxError
	var typeErr *json.UnmarshalTypeError
	var offset int64
	switch {
	case errors.As(err, &syntaxErr):
		offset = syntaxErr.Offset
	case errors.As(err, &typeErr):
		offset = typeErr.Offset
	default:
		return err
	}
	before := data[:min(int(offset), len(data))]
	line := bytes.Count(before, []byte("\n")) + 1
	col := len(before) - bytes.LastIndexByte(before, '\n')
	return fmt.Errorf("line %d, column %d: %w", line, col, err)
}

// Marshal returns v as JSON with two-space indentation and a final newline.
func Marshal(v any) string {
	return encode(v, "  ")
}

// Compact returns v as JSON on one line.
func Compact(v any) string {
	return strings.TrimSuffix(encode(v, ""), "\n")
}

// encode leaves <, > and & as they are, as configlet has always written them.
func encode(v any, indent string) string {
	var b bytes.Buffer
	enc := json.NewEncoder(&b)
	enc.SetEscapeHTML(false)
	enc.SetIndent("", indent)
	if err := enc.Encode(v); err != nil {
		panic(err)
	}
	return b.String()
}
