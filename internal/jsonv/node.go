// Package jsonv holds a JSON value type that keeps the order of object keys,
// a strict parser that reports errors with a line and column, and a lenient
// decoder into Go structs.
//
// Configlet writes JSON values back to track files and prints them in error
// messages, so the formatting here (for example, how floats are written) is
// part of configlet's output.
package jsonv

import (
	"strconv"
	"strings"
)

type Kind int

const (
	Null Kind = iota
	Bool
	Int
	Float
	String
	Object
	Array
)

// Node is a JSON value. Object keys keep their insertion order, and a
// repeated key keeps its first position but takes the last value.
type Node struct {
	Kind  Kind
	Bool  bool
	Int   int64
	Float float64
	// Str holds a string value. When Raw is true, it holds the text of a
	// number that doesn't fit an int64 or float64, which is written unquoted.
	Str    string
	Raw    bool
	Elems  []*Node
	Keys   []string
	Fields map[string]*Node
}

func NewObject() *Node { return &Node{Kind: Object, Fields: map[string]*Node{}} }

// Set adds or replaces the value for key.
func (n *Node) Set(key string, val *Node) {
	if _, ok := n.Fields[key]; !ok {
		n.Keys = append(n.Keys, key)
	}
	n.Fields[key] = val
}

// Get returns the value for key, or nil if n is not an object or lacks key.
func (n *Node) Get(key string) *Node {
	if n == nil || n.Kind != Object {
		return nil
	}
	return n.Fields[key]
}

func (n *Node) Has(key string) bool { return n.Get(key) != nil }

// Len returns the number of items in an array or object.
func (n *Node) Len() int {
	switch n.Kind {
	case Array:
		return len(n.Elems)
	case Object:
		return len(n.Keys)
	}
	return 0
}

// GetStr returns the string value, or "" if n is not a string.
func (n *Node) GetStr() string {
	if n == nil || n.Kind != String {
		return ""
	}
	return n.Str
}

// GetBool returns the bool value, or false if n is not a bool.
func (n *Node) GetBool() bool {
	return n != nil && n.Kind == Bool && n.Bool
}

// String returns n as compact JSON.
func (n *Node) String() string {
	var b strings.Builder
	n.writeCompact(&b)
	return b.String()
}

func (n *Node) writeCompact(b *strings.Builder) {
	switch n.Kind {
	case Array:
		b.WriteByte('[')
		for i, e := range n.Elems {
			if i > 0 {
				b.WriteByte(',')
			}
			e.writeCompact(b)
		}
		b.WriteByte(']')
	case Object:
		b.WriteByte('{')
		for i, k := range n.Keys {
			if i > 0 {
				b.WriteByte(',')
			}
			b.WriteString(Quote(k))
			b.WriteByte(':')
			n.Fields[k].writeCompact(b)
		}
		b.WriteByte('}')
	default:
		n.writeScalar(b)
	}
}

func (n *Node) writeScalar(b *strings.Builder) {
	switch n.Kind {
	case String:
		if n.Raw {
			b.WriteString(n.Str)
		} else {
			b.WriteString(Quote(n.Str))
		}
	case Int:
		b.WriteString(strconv.FormatInt(n.Int, 10))
	case Float:
		b.WriteString(FormatFloat(n.Float))
	case Bool:
		b.WriteString(strconv.FormatBool(n.Bool))
	case Null:
		b.WriteString("null")
	}
}

// Pretty returns n as JSON with two-space indentation.
func (n *Node) Pretty() string {
	var b strings.Builder
	n.writePretty(&b, 0, false)
	return b.String()
}

func (n *Node) writePretty(b *strings.Builder, indent int, inArray bool) {
	if inArray {
		b.WriteString(strings.Repeat(" ", indent))
	}
	switch {
	case n.Kind == Object && len(n.Keys) > 0:
		b.WriteString("{\n")
		for i, k := range n.Keys {
			if i > 0 {
				b.WriteString(",\n")
			}
			b.WriteString(strings.Repeat(" ", indent+2))
			b.WriteString(Quote(k))
			b.WriteString(": ")
			n.Fields[k].writePretty(b, indent+2, false)
		}
		b.WriteString("\n" + strings.Repeat(" ", indent) + "}")
	case n.Kind == Array && len(n.Elems) > 0:
		b.WriteString("[\n")
		for i, e := range n.Elems {
			if i > 0 {
				b.WriteString(",\n")
			}
			e.writePretty(b, indent+2, true)
		}
		b.WriteString("\n" + strings.Repeat(" ", indent) + "]")
	case n.Kind == Object:
		b.WriteString("{}")
	case n.Kind == Array:
		b.WriteString("[]")
	default:
		n.writeScalar(b)
	}
}

// Quote returns s as a JSON string. It escapes only what configlet has always
// escaped, so that formatted files stay byte-for-byte the same.
func Quote(s string) string {
	var b strings.Builder
	b.Grow(len(s) + 2)
	b.WriteByte('"')
	for i := 0; i < len(s); i++ {
		switch c := s[i]; c {
		case '\n':
			b.WriteString(`\n`)
		case '\b':
			b.WriteString(`\b`)
		case '\f':
			b.WriteString(`\f`)
		case '\t':
			b.WriteString(`\t`)
		case '\r':
			b.WriteString(`\r`)
		case '"':
			b.WriteString(`\"`)
		case '\\':
			b.WriteString(`\\`)
		case '\v':
			b.WriteString(`\u000b`)
		default:
			if c < 0x20 {
				const hex = "0123456789ABCDEF"
				b.WriteString(`\u00`)
				b.WriteByte(hex[c>>4])
				b.WriteByte(hex[c&0xf])
			} else {
				b.WriteByte(c)
			}
		}
	}
	b.WriteByte('"')
	return b.String()
}

// FormatFloat writes f with the shortest digits that read back as f. It uses
// plain notation when the decimal point falls within 6 places before or 17
// places after the first digit, and always includes a '.' or an exponent.
// For example: 1.0, 0.000001, 1e-07, 1e+17.
func FormatFloat(f float64) string {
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
