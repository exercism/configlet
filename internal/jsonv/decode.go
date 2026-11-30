package jsonv

import (
	"encoding"
	"fmt"
	"reflect"
	"strconv"
	"strings"
	"sync"
)

// DecodeError reports where Decode found unexpected input.
type DecodeError struct {
	Msg    string
	Offset int
}

func (e *DecodeError) Error() string { return fmt.Sprintf("%s At offset: %d", e.Msg, e.Offset) }

// KeyRecorder is implemented by structs that want to know the keys of the
// JSON object they were decoded from, in order.
type KeyRecorder interface{ RecordKey(key string) }

// AfterDecoder is implemented by structs that check themselves once decoded.
type AfterDecoder interface{ AfterDecode() }

// StringSet decodes from a JSON array of strings, dropping repeated values.
type StringSet []string

func (s *StringSet) add(v string) {
	for _, x := range *s {
		if x == v {
			return
		}
	}
	*s = append(*s, v)
}

// Decode reads data into the struct pointed to by v. It is lenient in the way
// configlet has always been when it reads track files: it ignores unknown keys
// and trailing commas, and it treats null as the zero value.
//
// A field's tag gives its key, as in `json:"average_run_time,camel"`. With
// "camel", the camelCase key also matches. With "concept" or "practice", the
// field is decoded only when kind is that value.
func Decode(data string, v any, kind string) (err error) {
	d := &decoder{s: data, kind: kind}
	defer func() {
		if r := recover(); r != nil {
			e, ok := r.(error)
			if !ok {
				panic(r)
			}
			err = e
		}
	}()
	d.value(reflect.ValueOf(v).Elem())
	return nil
}

type decoder struct {
	s    string
	i    int
	kind string
}

var (
	nodeType      = reflect.TypeOf((*Node)(nil))
	stringSetType = reflect.TypeOf(StringSet(nil))
	enumType      = reflect.TypeOf((*encoding.TextUnmarshaler)(nil)).Elem()
)

func (d *decoder) fail(msg string) {
	panic(&DecodeError{msg, d.i})
}

func (d *decoder) eatSpace() {
	for d.i < len(d.s) && strings.IndexByte(" \n\t\r", d.s[d.i]) >= 0 {
		d.i++
	}
}

func (d *decoder) eatChar(c byte) {
	d.eatSpace()
	if d.i >= len(d.s) {
		d.fail(fmt.Sprintf("Expected %c but end reached.", c))
	}
	if d.s[d.i] != c {
		d.fail(fmt.Sprintf("Expected %c but got %c instead.", c, d.s[d.i]))
	}
	d.i++
}

func (d *decoder) peek(c byte) bool { return d.i < len(d.s) && d.s[d.i] == c }

func (d *decoder) skipWord(w string) bool {
	if strings.HasPrefix(d.s[d.i:], w) {
		d.i += len(w)
		return true
	}
	return false
}

// symbol reads an unquoted value, such as a number.
func (d *decoder) symbol() string {
	d.eatSpace()
	start := d.i
	for d.i < len(d.s) && strings.IndexByte(",}] \n\t\r", d.s[d.i]) < 0 {
		d.i++
	}
	return d.s[start:d.i]
}

func (d *decoder) value(v reflect.Value) {
	switch t := v.Type(); {
	case t == nodeType:
		v.Set(reflect.ValueOf(d.node()))
	case t == stringSetType:
		d.set(v)
	case reflect.PointerTo(t).Implements(enumType):
		d.enum(v)
	case t.Kind() == reflect.String:
		v.SetString(d.str())
	case t.Kind() == reflect.Bool:
		d.eatSpace()
		if d.skipWord("true") {
			v.SetBool(true)
		} else if !d.skipWord("false") {
			d.fail("Boolean true or false expected.")
		}
	case t.Kind() == reflect.Int:
		v.SetInt(d.int())
	case t.Kind() == reflect.Slice:
		d.eatChar('[')
		for d.i < len(d.s) {
			d.eatSpace()
			if d.peek(']') {
				break
			}
			elem := reflect.New(t.Elem()).Elem()
			d.value(elem)
			v.Set(reflect.Append(v, elem))
			d.eatSpace()
			if !d.peek(',') {
				break
			}
			d.i++
		}
		d.eatChar(']')
	case t.Kind() == reflect.Pointer:
		d.eatSpace()
		if d.skipWord("null") {
			return
		}
		p := reflect.New(t.Elem())
		d.value(p.Elem())
		v.Set(p)
	case t.Kind() == reflect.Struct:
		d.eatSpace()
		if d.skipWord("null") {
			return
		}
		d.eatChar('{')
		d.object(v)
		d.eatChar('}')
	default:
		panic("jsonv: unsupported type " + t.String())
	}
}

func (d *decoder) str() string {
	d.eatSpace()
	if d.skipWord("null") {
		return ""
	}
	d.eatChar('"')
	var b []byte
	for d.i < len(d.s) && d.s[d.i] != '"' {
		c := d.s[d.i]
		if c == '\\' && d.i+1 < len(d.s) {
			d.i++
			switch c = d.s[d.i]; c {
			case 'b', 'f', 'n', 'r', 't':
				b = append(b, "\b\f\n\r\t"[strings.IndexByte("bfnrt", c)])
			case 'u':
				b = appendRune(b, d.unicodeEscape())
			default:
				b = append(b, c)
			}
		} else {
			b = append(b, c)
		}
		d.i++
	}
	d.eatChar('"')
	return string(b)
}

func (d *decoder) hex4() int {
	if d.i+4 > len(d.s) {
		panic(fmt.Errorf("invalid hex integer: %s", d.s[d.i:]))
	}
	h := d.s[d.i : d.i+4]
	r, err := strconv.ParseUint(h, 16, 16)
	if err != nil {
		panic(fmt.Errorf("invalid hex integer: %s", h))
	}
	d.i += 3
	return int(r)
}

func (d *decoder) unicodeEscape() int {
	d.i++
	r := d.hex4()
	if r&0xfc00 == 0xd800 {
		d.i++
		if !d.peek('\\') {
			d.fail("Found an Orphan Surrogate.")
		}
		d.i++
		if !d.peek('u') {
			d.fail("Found an Orphan Surrogate.")
		}
		d.i++
		if next := d.hex4(); next&0xfc00 == 0xdc00 {
			r = 0x10000 + ((r-0xd800)<<10 | (next - 0xdc00))
		}
	}
	return r
}

func (d *decoder) int() int64 {
	d.eatSpace()
	if d.peek('+') {
		d.i++
	}
	negative := d.peek('-')
	if negative {
		d.i++
	}
	d.eatSpace()
	start := d.i
	var n uint64
	for d.i < len(d.s) && isDigit(d.s[d.i]) {
		n = n*10 + uint64(d.s[d.i]-'0')
		d.i++
	}
	if d.i == start {
		d.fail("Number expected.")
	}
	if negative {
		return -int64(n)
	}
	return int64(n)
}

func (d *decoder) set(v reflect.Value) {
	var set StringSet
	d.eatChar('[')
	for {
		d.eatSpace()
		if d.peek(']') {
			break
		}
		set.add(d.str())
		d.eatSpace()
		if d.peek(',') {
			d.i++
		}
	}
	d.eatChar(']')
	v.Set(reflect.ValueOf(set))
}

func (d *decoder) enum(v reflect.Value) {
	d.eatSpace()
	u := v.Addr().Interface().(encoding.TextUnmarshaler)
	if d.peek('"') {
		if u.UnmarshalText([]byte(d.str())) != nil {
			d.fail("Can't parse enum.")
		}
		return
	}
	// An unquoted number gives the enum value by its position.
	n, err := strconv.Atoi(d.symbol())
	if err != nil {
		d.fail("Can't parse enum.")
	}
	v.SetInt(int64(n))
}

type field struct {
	index int
	key   string
	camel string
	kind  string
}

var fieldCache sync.Map

func fieldsOf(t reflect.Type) []field {
	if f, ok := fieldCache.Load(t); ok {
		return f.([]field)
	}
	var fields []field
	for i := range t.NumField() {
		tag := t.Field(i).Tag.Get("json")
		if tag == "" || tag == "-" {
			continue
		}
		name, opts, _ := strings.Cut(tag, ",")
		f := field{index: i, key: name}
		for _, opt := range strings.Split(opts, ",") {
			switch opt {
			case "camel":
				f.camel = camelCase(name)
			case "concept", "practice":
				f.kind = opt
			}
		}
		fields = append(fields, f)
	}
	fieldCache.Store(t, fields)
	return fields
}

func camelCase(s string) string {
	parts := strings.Split(s, "_")
	for i := 1; i < len(parts); i++ {
		parts[i] = strings.ToUpper(parts[i][:1]) + parts[i][1:]
	}
	return strings.Join(parts, "")
}

func (d *decoder) object(v reflect.Value) {
	fields := fieldsOf(v.Type())
	recorder, _ := v.Addr().Interface().(KeyRecorder)
	for d.i < len(d.s) {
		d.eatSpace()
		if d.peek('}') {
			break
		}
		key := d.str()
		d.eatChar(':')
		if recorder != nil {
			recorder.RecordKey(key)
		}
		matched := false
		for _, f := range fields {
			if (key == f.key || key == f.camel) && (f.kind == "" || f.kind == d.kind) {
				fv := reflect.New(v.Field(f.index).Type()).Elem()
				d.value(fv)
				v.Field(f.index).Set(fv)
				matched = true
				break
			}
		}
		if !matched {
			d.skip()
		}
		d.eatSpace()
		if !d.peek(',') {
			break
		}
		d.i++
	}
	if a, ok := v.Addr().Interface().(AfterDecoder); ok {
		a.AfterDecode()
	}
}

// skip reads past a value that no field wants.
func (d *decoder) skip() {
	d.eatSpace()
	switch {
	case d.peek('{'):
		d.eatChar('{')
		for d.i < len(d.s) {
			d.eatSpace()
			if d.peek('}') {
				break
			}
			d.skip()
			d.eatChar(':')
			d.skip()
			d.eatSpace()
			if d.peek(',') {
				d.i++
			}
		}
		d.eatChar('}')
	case d.peek('['):
		d.eatChar('[')
		for d.i < len(d.s) {
			d.eatSpace()
			if d.peek(']') {
				break
			}
			d.skip()
			d.eatSpace()
			if d.peek(',') {
				d.i++
			}
		}
		d.eatChar(']')
	case d.peek('"'):
		d.str()
	default:
		d.symbol()
	}
}

// node reads any JSON value into a Node.
func (d *decoder) node() *Node {
	d.eatSpace()
	switch {
	case d.peek('{'):
		n := NewObject()
		d.eatChar('{')
		for d.i < len(d.s) {
			d.eatSpace()
			if d.peek('}') {
				break
			}
			k := d.str()
			d.eatChar(':')
			n.Set(k, d.node())
			d.eatSpace()
			if d.peek(',') {
				d.i++
			}
		}
		d.eatChar('}')
		return n
	case d.peek('['):
		n := &Node{Kind: Array}
		d.eatChar('[')
		for d.i < len(d.s) {
			d.eatSpace()
			if d.peek(']') {
				break
			}
			n.Elems = append(n.Elems, d.node())
			d.eatSpace()
			if d.peek(',') {
				d.i++
			}
		}
		d.eatChar(']')
		return n
	case d.peek('"'):
		return &Node{Kind: String, Str: d.str()}
	}
	switch s := d.symbol(); {
	case s == "null":
		return &Node{Kind: Null}
	case s == "true" || s == "false":
		return &Node{Kind: Bool, Bool: s == "true"}
	case s != "" && strings.IndexByte("0123456789-+", s[0]) >= 0:
		if i, err := strconv.ParseInt(s, 10, 64); err == nil {
			return &Node{Kind: Int, Int: i}
		}
		if f, err := strconv.ParseFloat(s, 64); err == nil {
			return &Node{Kind: Float, Float: f}
		}
		d.fail("Invalid number.")
	}
	d.fail("Unexpected.")
	return nil
}
