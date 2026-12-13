// backdrop.go: the Digital Rain background for micro (https://github.com/micro-editor/micro).
//
// Copyright (c) 2026 Helsing. MIT license (see ports/LICENSE).
//
// WHAT THIS NEEDS TO WORK IN MICRO
//
//   - micro's source (tested on commit 6897560, November 2026) and Go 1.19
//     or newer (micro's own minimum). Tested with Go 1.27.4.
//   - This file in micro's internal/display/ folder and the Go core
//     ports/go/bgcore/bgcore.go copied to internal/bgcore/. apply.sh in
//     this folder does both.
//   - One one-line hook in micro (micro.patch in this folder), in
//     internal/display/bufwindow.go, (*BufWindow).Display(), right after
//     w.displayBuffer():
//     w.displayBackdrop()
//   - A terminal with 24-bit colour. micro uses it when the terminal says
//     so (COLORTERM=truecolor); `set truecolor on` forces it. And a font
//     with the half-width katakana; most terminals fall back to one.
//   - Nothing beyond Go's standard library and the tcell package micro
//     already uses.
//
// HOW TO TURN IT ON
//
// It is off until you turn it on, inside micro (Ctrl-e opens the command
// bar) or in ~/.config/micro/settings.json:
//
//	set digitalrain on               green rain ("off" turns it off)
//	set digitalrain 9f3044           rain in any colour, as RRGGBB
//	set digitalrain rainbow          Rainbow Rain
//	set digitalrainspeed 3           1..10
//	set digitalrainintensity 10      1..10
//	set digitalrainbg 1e1e2e         the background colour the trails fade
//	                                 into, when the colour scheme uses the
//	                                 terminal's own (see below)
//
// `set` saves the setting, so it stays on next time.
//
// HOW IT DRAWS
//
// micro redraws the whole screen on every event and tcell sends only the
// cells that changed. After a window's text is drawn, the hook looks at
// each row of the text area, finds the first and last cells micro put
// something in, keeps 3 plain cells either side (the line rule,
// bgcore.SolidSpan) and paints the rain into the blank cells outside. Rows
// past the end of the buffer are all rain. Because it reads what micro
// actually drew, tabs, wide characters, soft wrap and the sideways scroll
// come out right. It only paints a cell micro left blank on the colour
// scheme's plain background, so the cursor line, selections, search
// matches and the colour column keep their own look. A goroutine advances
// the rain 24 times a second and asks micro for a redraw when it moved.
// The rain spans the whole screen, so it runs on across split windows.
//
// With a colour scheme whose background is the terminal's own (micro's
// default scheme), the trails fade toward black over the terminal's
// background; set digitalrainbg to your terminal's background colour for
// exact fading.
//
// KNOWN LIMITS
//
//   - Lines that wrap: the extra rows of a wrapped line count as their own
//     rows, so each gets the line rule on its own text.
//   - The cursor line (micro's `cursorline`, on by default) keeps its plain
//     colour all the way across; `set cursorline off` gives that row rain too.
//   - Terminal panes (`term`) are not painted.

package display

import (
	"math/rand"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/micro-editor/micro/v2/internal/bgcore"
	"github.com/micro-editor/micro/v2/internal/config"
	"github.com/micro-editor/micro/v2/internal/screen"
	"github.com/micro-editor/tcell/v2"
)

// bd is the running rain, shared by the drawing code (micro's main loop)
// and the ticker goroutine.
var bd struct {
	mu               sync.Mutex
	setting          string // the digitalrain setting it was made for
	color            uint32
	rain             *bgcore.Rain
	cells            []bgcore.Cell
	w, h             int
	base             uint32
	transparent      bool
	fresh            bool // cells match the rain as it is now
	speed, intensity int
}

func init() {
	// micro's own global options, so `set` and settings.json know them.
	// (config.RegisterGlobalOption cannot be used this early: micro has not
	// made its settings table yet.)
	config.DefaultGlobalOnlySettings["digitalrain"] = "off"
	config.DefaultGlobalOnlySettings["digitalrainspeed"] = float64(3)
	config.DefaultGlobalOnlySettings["digitalrainintensity"] = float64(10)
	config.DefaultGlobalOnlySettings["digitalrainbg"] = ""
	go func() {
		last := time.Now()
		for now := range time.Tick(time.Second / 24) {
			dt := now.Sub(last).Seconds()
			last = now
			bd.mu.Lock()
			moved := bd.rain != nil && bd.rain.Advance(dt, bd.speed)
			if moved {
				bd.fresh = false
			}
			bd.mu.Unlock()
			if moved {
				screen.Redraw()
			}
		}
	}()
}

func level(name string, def int) int {
	if v, ok := config.GetGlobalOption(name).(float64); ok && v >= 1 && v <= 10 {
		return int(v)
	}
	return def
}

func rgb(c uint32) tcell.Color {
	return tcell.NewRGBColor(int32(c>>16), int32(c>>8&0xff), int32(c&0xff))
}

// rainColor reads the digitalrain setting: the colour, and false when off.
func rainColor(v string) (uint32, bool) {
	v = strings.ToLower(strings.TrimPrefix(strings.TrimSpace(v), "#"))
	switch v {
	case "", "off", "0", "false":
		return 0, false
	case "rainbow":
		return bgcore.RainRainbow, true
	}
	if len(v) == 6 {
		if c, err := strconv.ParseUint(v, 16, 32); err == nil {
			return uint32(c), true
		}
	}
	return bgcore.RainDefault, true // "on" or anything else: green
}

// displayBackdrop paints the rain around this window's text. It runs in
// Display(), right after displayBuffer().
func (w *BufWindow) displayBackdrop() {
	setting, _ := config.GetGlobalOption("digitalrain").(string)
	_, defBg, _ := config.DefStyle.Decompose()
	base, transparent := uint32(0), true
	if defBg != tcell.ColorDefault {
		r, g, b := defBg.RGB()
		base, transparent = uint32(r)<<16|uint32(g)<<8|uint32(b), false
	} else if v, err := strconv.ParseUint(strings.TrimPrefix(config.GetGlobalOption("digitalrainbg").(string), "#"), 16, 32); err == nil && v <= 0xffffff {
		base, transparent = uint32(v), false
	}

	bd.mu.Lock()
	defer bd.mu.Unlock()
	bd.speed, bd.intensity = level("digitalrainspeed", 3), level("digitalrainintensity", 10)
	if setting != bd.setting {
		color, on := rainColor(setting)
		if on != (bd.rain != nil) {
			bd.rain, bd.w, bd.h = nil, 0, 0
			if on {
				bd.rain = bgcore.NewRain(uint32(rand.Int31()))
			}
		}
		bd.setting, bd.color, bd.fresh = setting, color, false
	}
	if bd.rain == nil || w.Buf == nil {
		return
	}
	sw, sh := screen.Screen.Size()
	if sw != bd.w || sh != bd.h {
		bd.w, bd.h, bd.fresh = sw, sh, false
		bd.rain.Resize(sw, sh)
	}
	if base != bd.base || transparent != bd.transparent {
		bd.base, bd.transparent, bd.fresh = base, transparent, false
	}
	if !bd.fresh {
		bd.cells = bd.rain.Paint(base, bd.color, bd.intensity, bd.cells)
		bd.fresh = true
	}

	x0 := w.X + w.gutterOffset
	for y := w.Y; y < w.Y+w.bufHeight && y < sh; y++ {
		// What did micro draw on this row?
		first, end := -1, 0
		for x := 0; x < w.bufWidth; x++ {
			if r, _, _, _ := screen.Screen.GetContent(x0+x, y); r != ' ' && r != 0 {
				if first < 0 {
					first = x
				}
				end = x + 1
			}
		}
		from, to := 0, 0 // a blank row is all rain
		if first >= 0 {
			from, to = bgcore.SolidSpan(first, end)
		}
		for x := 0; x < w.bufWidth; x++ {
			sx := x0 + x
			if (x >= from && x < to) || sx >= sw {
				continue
			}
			r, _, st, _ := screen.Screen.GetContent(sx, y)
			if _, bg, _ := st.Decompose(); (r != ' ' && r != 0) || bg != defBg {
				continue
			}
			c := bd.cells[y*sw+sx]
			style := st.Foreground(rgb(c.Fg)).Reverse(false)
			if !transparent {
				style = style.Background(rgb(c.Bg))
			}
			screen.Screen.SetContent(sx, y, c.Ch, nil, style)
		}
	}
}
