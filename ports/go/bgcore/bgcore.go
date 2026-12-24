// Package bgcore: the Digital Rain background (and Rainbow Rain) for text editors.
//
// Only the standard library. The core never draws: each frame it fills one
// Cell per screen position with what goes *behind* the editor's text, and
// the line rule (LineSpan, SolidSpan) says which cells the editor keeps for
// its own text on the theme background. Everything follows ../../SPEC.md.
//
// Go may fuse a*b+c into one fused multiply-add, which rounds differently
// from the spec (and the other ports). An explicit float64(...) conversion
// stops that, so every product that is then added to is written as
// float64(a*b). Keep that when editing.
//
// INTEGRATING INTO AN EDITOR: what your editor has to give this core
//
//  1. Drawing one cell. A way to put a character with a 24-bit foreground
//     and background at screen position (x, y), after the editor has drawn
//     its own text (or underneath it). Truecolor terminal needed; without
//     it, map the colours to the nearest of 256 yourself.
//  2. The theme background, as 0xRRGGBB. The rain's cells always carry it
//     as their background; if the theme has none (a see-through terminal),
//     pass 0 and draw the cells with no background at all.
//  3. A timer, about 24 times a second, that calls rain.Advance(dt, speed)
//     with dt = seconds since the last call, then rain.Paint, then asks the
//     editor to redraw. rain.Advance returns false when nothing moved.
//  4. For each visible row, the text of the buffer line shown there (or
//     nothing for rows past the end of the file), the tab width and the
//     horizontal scroll. LineSpan turns a line into the columns the
//     editor keeps for its text; everything else is background.
//  5. A rain colour: 0xRRGGBB (one of RainPalette or any other), or
//     RainRainbow for Rainbow Rain.
//
// THE FRAME, in short
//
//	rain.Resize(screen_cols, screen_rows)   on start and on every resize
//	rain.Advance(dt, speed); rain.Paint(...)   fills cells[y * cols + x]
//	for each visible row y of each window:
//	    from, to = LineSpan(line, tab_width) minus horizontal scroll
//	    for each text column x outside [from, to):
//	        if the editor left that cell blank on the theme background:
//	            draw cells[screen_y * cols + screen_x]
//
// The cell grid covers the whole screen, so the rain runs on across split
// windows: index it by screen position, not window position. Only paint
// cells the editor left plain, so the cursor line, selections and
// diagnostics keep their own look. Speed and intensity are levels 1..10.
// Working examples for real editors are in examples/ (see its READMEs).
//
// Tested with Go 1.27.4 (macOS): `go test ./...` in this folder checks it
// against the golden frames.
package bgcore

import (
	"math"
	"unicode/utf8"
)

// Cell is one screen cell: a character and two 0xRRGGBB colours.
type Cell struct {
	Ch     rune
	Fg, Bg uint32
}

// Levels is the number of intensity and speed levels (1..10).
const Levels = 10

var strengthTable = [10]float64{0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0}

// ================================================================ helpers

func levelIndex(level int) int {
	if level < 1 {
		return 0
	}
	if level > Levels {
		return Levels - 1
	}
	return level - 1
}

func clamp(v, lo, hi float64) float64 {
	if v < lo {
		return lo
	}
	if v > hi {
		return hi
	}
	return v
}

// round is the spec's round, only ever used on non-negative values.
func round(v float64) float64 { return math.Floor(v + 0.5) }

// Strength is intensity 1..10 as a blend strength 0.05..1.
func Strength(level int) float64 { return strengthTable[levelIndex(level)] }

// Mix blends two 0xRRGGBB colours; t is clamped to 0..1.
func Mix(a, b uint32, t float64) uint32 {
	t = clamp(t, 0, 1)
	var out uint32
	for shift := 16; shift >= 0; shift -= 8 {
		x := float64((a >> shift) & 0xff)
		y := float64((b >> shift) & 0xff)
		out |= uint32(round(x+float64((y-x)*t))) << shift
	}
	return out
}

// Hash01 is the one random source: a stateless hash of three integers to
// [0, 1), integer only. seed < 2^31, a < 2^40, b < 2^30.
func Hash01(seed, a, b uint64) float64 {
	const p = 67108859
	mix := func(h uint64) uint64 {
		h %= p
		h = (h*h + 11) % p
		h = (h*40503 + h/4093 + 7) % p
		return (h*h + 23) % p
	}
	return float64(mix(mix(mix(seed)+a)+b*977+1)) / p
}

// ================================================================ digital rain

// RainDefault is the rain's colour as installed.
const RainDefault uint32 = 0x00ff00

// RainRainbow is Rainbow Rain: a mode, not a colour.
const RainRainbow uint32 = 0x01000000

// RainPalette holds the 36 Rain Color swatches, row by row.
var RainPalette = [36]uint32{
	0xffffff, 0xff9a9a, 0xffc48a, 0xfff08a, 0xa6ffb0, 0x9af6ff, 0x9abaff, 0xd2a6ff, 0xffa6e0,
	0xc0c0c0, 0xff3b3b, 0xff8c1a, 0xffe01a, 0x39ff14, 0x1af0ff, 0x3b7bff, 0xa64dff, 0xff4dc4,
	0x8a8a8a, 0xd62020, 0xd96d00, 0xd4b400, 0x1fbf3a, 0x00b8c4, 0x1f5ad6, 0x7a2fd6, 0xd62f9a,
	0x555555, 0x8f1414, 0x914800, 0x8c7700, 0x137a25, 0x00757d, 0x143a8f, 0x4f1d8f, 0x8f1f66,
}

var speedRain = [10]float64{0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55}

const (
	slots = 3000
	gone  = 77 // 0.95^77 < 2%: the glyph has faded away
)

// The characters, 71 in all, each one cell wide:
//   katakana (46): ｦ ｰ ｱ ｲ ｳ ｴ ｵ ｶ ｷ ｸ ｹ ｺ ｻ ｼ ｽ ｾ ｿ ﾀ ﾁ ﾂ ﾃ ﾄ ﾅ ﾆ
//                  ﾇ ﾈ ﾉ ﾊ ﾋ ﾌ ﾍ ﾎ ﾏ ﾐ ﾑ ﾒ ﾓ ﾔ ﾕ ﾖ ﾗ ﾘ ﾙ ﾚ ﾜ ﾝ
//     (U+FF66, then U+FF70 to U+FF9D except U+FF9B ﾛ, which reads as a box)
//   digits (12):   0 1 2 3 4 5 6 7 8 9 Ƨ Ɛ
//   symbols (13):  + - * : = " . < > | ¦ ^ _

// The pick table (95% katakana, 3 1/3% digits, 1 2/3% symbols) and
// fade[n] = 0.95^n by repeated multiplication.
var pick, fade = func() ([]rune, []float64) {
	kana := []rune{0xFF66} // ｦ, then ｰ and ｱ to ﾝ, without ﾛ (it reads as a box)
	for c := rune(0xFF70); c <= 0xFF9D; c++ {
		if c != 0xFF9B {
			kana = append(kana, c)
		}
	}
	digits := []rune("0123456789ƧƐ")
	symbols := []rune("+-*:=\".<>|¦^_")
	p := make([]rune, 0, slots)
	for i := 0; i < 2850; i++ {
		p = append(p, kana[i%len(kana)])
	}
	for i := 0; i < 100; i++ {
		p = append(p, digits[i%len(digits)])
	}
	for i := 0; i < 50; i++ {
		p = append(p, symbols[i%len(symbols)])
	}
	f := make([]float64, gone+1)
	f[0] = 1
	for n := 1; n <= gone; n++ {
		f[n] = f[n-1] * 0.95
	}
	return p, f
}()

type glyph struct {
	ch  rune
	age int // -1: empty
	hue int
}

// Rain is Digital Rain and Rainbow Rain.
type Rain struct {
	seed, counter uint64
	cols, rows    int
	drops         []int
	cells         []glyph
	hues          []int
	acc, rained   float64
}

// NewRain makes a rain (0 x 0 until resized).
func NewRain(seed uint32) *Rain { return &Rain{seed: uint64(seed & 0x7fffffff)} }

// rand is the random stream: Hash01(seed, n, 7) for n = 0, 1, 2, ...
func (r *Rain) rand() float64 {
	v := Hash01(r.seed, r.counter, 7)
	r.counter++
	return v
}

func (r *Rain) below(k int) int { return int(math.Floor(r.rand() * float64(k))) }

// Resize keeps what overlaps; new columns wait for their first stream.
func (r *Rain) Resize(cols, rows int) {
	cells := make([]glyph, cols*rows)
	for i := range cells {
		cells[i] = glyph{' ', -1, 0}
	}
	for y := 0; y < rows && y < r.rows; y++ {
		for x := 0; x < cols && x < r.cols; x++ {
			cells[y*cols+x] = r.cells[y*r.cols+x]
		}
	}
	// Columns in order, so the random stream is used the same everywhere.
	drops := make([]int, cols)
	hues := make([]int, cols)
	for x := 0; x < cols; x++ {
		if x < r.cols {
			drops[x], hues[x] = r.drops[x], r.hues[x]
		} else {
			drops[x], hues[x] = rows, x%36
		}
		if x < r.cols && drops[x] >= r.rows {
			drops[x] = rows
		}
	}
	r.cells, r.drops, r.hues, r.cols, r.rows = cells, drops, hues, cols, rows
}

// nextHue: a new stream in column x takes the next colour neither
// neighbour is using.
func (r *Rain) nextHue(x int) {
	left, right := -1, -1
	if x > 0 {
		left = r.hues[x-1]
	}
	if x+1 < r.cols {
		right = r.hues[x+1]
	}
	h := r.hues[x]
	for {
		h = (h + 1) % 36
		if h != left && h != right {
			break
		}
	}
	r.hues[x] = h
}

// entryRow is where a new stream starts: the top at first, later anywhere.
func (r *Rain) entryRow() int {
	if r.rained < 7.5 {
		return 0
	}
	above := r.rows / 2
	return r.below(r.rows+above) - above
}

func (r *Rain) step() {
	// 1. Everything fades; glyphs past 2% are gone.
	for i := range r.cells {
		if r.cells[i].age >= 0 {
			r.cells[i].age++
			if r.cells[i].age >= gone {
				r.cells[i].age = -1
			}
		}
	}
	// 2. Every drop lands a glyph and moves down; one past the bottom may
	// start again.
	for x := 0; x < r.cols; x++ {
		d := r.drops[x]
		if d >= 0 && d < r.rows {
			r.cells[d*r.cols+x] = glyph{pick[r.below(slots)], 0, r.hues[x]}
		}
		if d >= r.rows && r.rand() > 0.975 {
			r.drops[x] = r.entryRow()
			r.nextHue(x)
		} else {
			r.drops[x] = d + 1
		}
	}
}

// Advance moves the rain on by dt wall seconds. True when it moved.
func (r *Rain) Advance(dt float64, speedLevel int) bool {
	r.rained += math.Min(dt, 0.25)
	d := math.Min(dt, 0.25) * speedRain[levelIndex(speedLevel)]
	r.acc += float64(d * 24)
	n := 0
	for r.acc >= 1 && n < 8 {
		r.step()
		r.acc--
		n++
	}
	r.acc = math.Min(r.acc, 1)
	return n > 0
}

// Paint fills out (cols*rows, row by row). color: 0xRRGGBB or RainRainbow.
func (r *Rain) Paint(base, color uint32, intensityLevel int, out []Cell) []Cell {
	s := Strength(intensityLevel)
	// The fade is shown in steps of k, so a glyph changes colour only every
	// k steps (fainter settings need fewer shades).
	k := int(clamp(round(3/math.Sqrt(math.Max(s, 0.01))), 3, 8))
	out = out[:0]
	for _, g := range r.cells {
		cell := Cell{' ', base, base}
		if g.age >= 0 {
			// Rainbow Rain: the colour of the stream that left the glyph.
			c := color
			if color == RainRainbow {
				c = RainPalette[g.hue%36]
			}
			if g.age == 0 {
				c = Mix(c, 0xffffff, 0.5) // the head of a stream is brighter
			}
			if a := fade[g.age/k*k] * s; a >= 0.03 {
				cell = Cell{g.ch, Mix(base, c, a), base}
			}
		}
		out = append(out, cell)
	}
	return out
}

// ================================================================ line rule

// SolidSpan is the solid (theme background) span of a line in display
// columns, from the column of its first visible character and the column
// just after its last. The background shows outside [from, to).
func SolidSpan(first, end int) (from, to int) {
	from = first - 3
	if from < 0 {
		from = 0
	}
	return from, end + 3
}

var wide = [][2]rune{
	{0x1100, 0x115F}, {0x2E80, 0x303E}, {0x3041, 0x33FF}, {0x3400, 0x4DBF}, {0x4E00, 0x9FFF},
	{0xA000, 0xA4CF}, {0xAC00, 0xD7A3}, {0xF900, 0xFAFF}, {0xFE30, 0xFE4F}, {0xFF00, 0xFF60},
	{0xFFE0, 0xFFE6}, {0x1F300, 0x1F64F}, {0x1F900, 0x1F9FF}, {0x20000, 0x3FFFD},
}

// CharWidth is the display width of one rune under the spec's simple rule.
func CharWidth(c rune) int {
	for _, r := range wide {
		if c >= r[0] && c <= r[1] {
			return 2
		}
	}
	return 1
}

// LineSpan measures a line (tabs to multiples of tabWidth) and gives its
// solid span. A blank line gives (0, 0): all background. A byte that is not
// valid UTF-8 counts as one character.
func LineSpan(line string, tabWidth int) (from, to int) {
	if tabWidth < 1 {
		tabWidth = 1
	}
	col, first, end := 0, -1, 0
	for i := 0; i < len(line); {
		c, size := utf8.DecodeRuneInString(line[i:])
		if c == utf8.RuneError && size == 1 {
			c = rune(line[i])
		}
		i += size
		w := CharWidth(c)
		if c == '\t' {
			w = tabWidth - col%tabWidth
		}
		if c != ' ' && c != '\t' {
			if first < 0 {
				first = col
			}
			end = col + w
		}
		col += w
	}
	if first < 0 {
		return 0, 0
	}
	return SolidSpan(first, end)
}
