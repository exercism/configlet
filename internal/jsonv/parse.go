package jsonv

import (
	"fmt"
	"strconv"
	"strings"
)

// Parse parses data as a single JSON value. It rejects trailing commas and
// comments. A parse error has the form "file(line, col) Error: X expected".
func Parse(data, filename string) (node *Node, err error) {
	p := &parser{s: data, line: 1, filename: filename}
	defer func() {
		if r := recover(); r != nil {
			e, ok := r.(*SyntaxError)
			if !ok {
				panic(r)
			}
			err = e
		}
	}()
	p.next()
	node = p.value(0)
	p.eat(tokEOF)
	return node, nil
}

type SyntaxError struct{ Msg string }

func (e *SyntaxError) Error() string { return e.Msg }

type token int

const (
	tokError token = iota
	tokEOF
	tokString
	tokInt
	tokFloat
	tokTrue
	tokFalse
	tokNull
	tokCurlyLe
	tokCurlyRi
	tokBracketLe
	tokBracketRi
	tokColon
	tokComma
)

var tokenNames = [...]string{"invalid token", "EOF", "string literal", "int literal",
	"float literal", "true", "false", "null", "{", "}", "[", "]", ":", ","}

const depthLimit = 1000

// punctuation maps each single-character token to its kind, and every other
// byte to tokError.
var punctuation = [256]token{'[': tokBracketLe, '{': tokCurlyLe, ']': tokBracketRi,
	'}': tokCurlyRi, ',': tokComma, ':': tokColon}

type parser struct {
	s         string
	pos       int
	line      int
	lineStart int
	filename  string
	tok       token
	text      []byte // The text of the current string or number token.
}

// at returns the byte at i, or 0 past the end. Like the original parser,
// a NUL byte ends the input.
func (p *parser) at(i int) byte {
	if i < len(p.s) {
		return p.s[i]
	}
	return 0
}

func (p *parser) fail(expected string) {
	panic(&SyntaxError{fmt.Sprintf("%s(%d, %d) Error: %s expected",
		p.filename, p.line, p.pos-p.lineStart, expected)})
}

func (p *parser) eat(t token) {
	if p.tok != t {
		p.fail(tokenNames[t])
	}
	p.next()
}

func (p *parser) newline(pos int) int {
	if p.at(pos) == '\r' && p.at(pos+1) == '\n' {
		pos++
	}
	p.line++
	p.lineStart = pos + 1
	return pos + 1
}

func (p *parser) next() {
	p.text = p.text[:0]
	for {
		c := p.at(p.pos)
		if c == ' ' || c == '\t' {
			p.pos++
		} else if c == '\r' || c == '\n' {
			p.pos = p.newline(p.pos)
		} else {
			break
		}
	}
	c := p.at(p.pos)
	switch {
	case c == '-' || c == '.' || isDigit(c):
		p.number()
		if strings.ContainsAny(string(p.text), ".eE") {
			p.tok = tokFloat
		} else {
			p.tok = tokInt
		}
	case c == '"':
		p.tok = p.str()
	case c == 0:
		p.tok = tokEOF
	case isLetter(c) || c == '_':
		for isLetter(p.at(p.pos)) || isDigit(p.at(p.pos)) || p.at(p.pos) == '_' {
			p.text = append(p.text, p.at(p.pos))
			p.pos++
		}
		switch string(p.text) {
		case "null":
			p.tok = tokNull
		case "true":
			p.tok = tokTrue
		case "false":
			p.tok = tokFalse
		default:
			p.tok = tokError
		}
	default:
		p.pos++
		p.tok = punctuation[c]
	}
}

func isDigit(c byte) bool  { return c >= '0' && c <= '9' }
func isLetter(c byte) bool { return c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z' }

func (p *parser) digits() {
	for isDigit(p.at(p.pos)) {
		p.text = append(p.text, p.at(p.pos))
		p.pos++
	}
}

func (p *parser) number() {
	if p.at(p.pos) == '-' {
		p.text = append(p.text, '-')
		p.pos++
	}
	if p.at(p.pos) == '.' {
		p.text = append(p.text, "0."...)
		p.pos++
	} else {
		p.digits()
		if p.at(p.pos) == '.' {
			p.text = append(p.text, '.')
			p.pos++
		}
	}
	p.digits()
	if c := p.at(p.pos); c == 'e' || c == 'E' {
		p.text = append(p.text, c)
		p.pos++
		if c := p.at(p.pos); c == '+' || c == '-' {
			p.text = append(p.text, c)
			p.pos++
		}
		p.digits()
	}
}

func (p *parser) str() token {
	pos := p.pos + 1
	defer func() { p.pos = pos }()
	for {
		switch c := p.at(pos); c {
		case 0:
			return tokError
		case '"':
			pos++
			return tokString
		case '\\':
			switch e := p.at(pos + 1); e {
			case '\\', '"', '\'', '/':
				p.text = append(p.text, e)
				pos += 2
			case 'b', 'f', 'n', 'r', 't', 'v':
				p.text = append(p.text, "\b\f\n\r\t\v"[strings.IndexByte("bfnrtv", e)])
				pos += 2
			case 'u':
				pos += 2
				r := p.hex4(&pos)
				if r < 0 {
					return tokString
				}
				if r&0xfc00 == 0xd800 {
					if p.at(pos) != '\\' || p.at(pos+1) != 'u' {
						return tokString
					}
					pos += 2
					s := p.hex4(&pos)
					if s&0xfc00 != 0xdc00 || s <= 0 {
						return tokString
					}
					r = 0x10000 + ((r-0xd800)<<10 | (s - 0xdc00))
				}
				p.text = appendRune(p.text, r)
			default:
				p.text = append(p.text, c)
				pos++
			}
		case '\r', '\n':
			p.text = append(p.text, c)
			pos = p.newline(pos)
		default:
			p.text = append(p.text, c)
			pos++
		}
	}
}

func (p *parser) hex4(pos *int) int {
	r := 0
	for range 4 {
		v, err := strconv.ParseUint(string(p.at(*pos)), 16, 8)
		if err != nil {
			return -1
		}
		r = r<<4 | int(v)
		*pos++
	}
	return r
}

// appendRune encodes r as UTF-8, including lone surrogates, which the
// standard library would replace with U+FFFD.
func appendRune(b []byte, r int) []byte {
	switch {
	case r < 0x80:
		return append(b, byte(r))
	case r < 0x800:
		return append(b, byte(0xc0|r>>6), byte(0x80|r&0x3f))
	case r < 0x10000:
		return append(b, byte(0xe0|r>>12), byte(0x80|r>>6&0x3f), byte(0x80|r&0x3f))
	}
	return append(b, byte(0xf0|r>>18), byte(0x80|r>>12&0x3f), byte(0x80|r>>6&0x3f), byte(0x80|r&0x3f))
}

func (p *parser) value(depth int) *Node {
	var n *Node
	switch p.tok {
	case tokString:
		n = &Node{Kind: String, Str: string(p.text)}
	case tokInt:
		if i, err := strconv.ParseInt(string(p.text), 10, 64); err == nil {
			n = &Node{Kind: Int, Int: i}
		} else {
			n = &Node{Kind: String, Str: string(p.text), Raw: true}
		}
	case tokFloat:
		n = parseFloatNode(string(p.text))
	case tokTrue, tokFalse:
		n = &Node{Kind: Bool, Bool: p.tok == tokTrue}
	case tokNull:
		n = &Node{Kind: Null}
	case tokCurlyLe:
		if depth > depthLimit {
			p.fail("}")
		}
		n = NewObject()
		p.next()
		for p.tok != tokCurlyRi {
			if p.tok != tokString {
				p.fail("string literal as key")
			}
			key := string(p.text)
			p.next()
			p.eat(tokColon)
			n.Set(key, p.value(depth+1))
			if p.tok != tokComma {
				break
			}
			p.next()
			if p.tok == tokCurlyRi {
				p.fail("found trailing comma. } or key/value pair")
			}
		}
		p.eat(tokCurlyRi)
		return n
	case tokBracketLe:
		if depth > depthLimit {
			p.fail("]")
		}
		n = &Node{Kind: Array}
		p.next()
		for p.tok != tokBracketRi {
			n.Elems = append(n.Elems, p.value(depth+1))
			if p.tok != tokComma {
				break
			}
			p.next()
			if p.tok == tokBracketRi {
				p.fail("found trailing comma. ] or array item")
			}
		}
		p.eat(tokBracketRi)
		return n
	default:
		p.fail("{")
	}
	p.next()
	return n
}

// parseFloatNode returns a Float node, or a raw number if s is not a valid
// float (for example, "1e").
func parseFloatNode(s string) *Node {
	f, err := strconv.ParseFloat(s, 64)
	if err != nil && !strings.Contains(err.Error(), "range") {
		return &Node{Kind: String, Str: s, Raw: true}
	}
	return &Node{Kind: Float, Float: f}
}
