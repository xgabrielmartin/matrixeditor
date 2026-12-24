-- bgcore.lua: the Digital Rain background (and Rainbow Rain) for text editors.
--
-- Pure Lua 5.1 (also runs on LuaJIT, Lua 5.2-5.4 and gopher-lua): no bit
-- operations, no utf8 library, no C modules. It never draws: each frame it
-- fills three flat arrays (glyph code point, fg, bg; 1-based, row by row)
-- with what goes *behind* the editor's text. The line rule (line_span /
-- solid_span) says which cells the editor keeps for its own text.
--
-- Everything follows ../SPEC.md; section names in the comments match.
--
--   local bg = require("bgcore")
--   local rain = bg.Rain.new(seed)
--   rain:resize(cols, rows)
--   local out = bg.new_frame()
--   if rain:advance(dt, speed) then rain:paint(theme_bg, bg.RAIN_DEFAULT, intensity, out) end
--   -- out.ch[i], out.fg[i], out.bg[i] for i = y * cols + x + 1
--
-- INTEGRATING INTO AN EDITOR: what your editor has to give this core
--
--  1. Drawing one cell. A way to put a character with a 24-bit foreground
--     and background at screen position (x, y), after the editor has drawn
--     its own text (or underneath it). Truecolor terminal needed; without
--     it, map the colours to the nearest of 256 yourself.
--  2. The theme background, as 0xRRGGBB. The rain's cells always carry it
--     as their background; if the theme has none (a see-through terminal),
--     pass 0 and draw the cells with no background at all.
--  3. A timer, about 24 times a second, that calls rain:advance(dt, speed)
--     with dt = seconds since the last call, then rain:paint, then asks the
--     editor to redraw. rain:advance returns false when nothing moved.
--  4. For each visible row, the text of the buffer line shown there (or
--     nothing for rows past the end of the file), the tab width and the
--     horizontal scroll. bg.line_span turns a line into the columns the
--     editor keeps for its text; everything else is background.
--  5. A rain colour: 0xRRGGBB (one of bg.RAIN_PALETTE or any other), or
--     bg.RAIN_RAINBOW for Rainbow Rain.
--
-- THE FRAME, in short
--
--     rain:resize(screen_cols, screen_rows)   on start and on every resize
--     rain:advance(dt, speed); rain:paint(...)   fills cells[y * cols + x]
--     for each visible row y of each window:
--         from, to = bg.line_span(line, tab_width) minus horizontal scroll
--         for each text column x outside [from, to):
--             if the editor left that cell blank on the theme background:
--                 draw cells[screen_y * cols + screen_x]
--
-- The cell grid covers the whole screen, so the rain runs on across split
-- windows: index it by screen position, not window position. Only paint
-- cells the editor left plain, so the cursor line, selections and
-- diagnostics keep their own look. Speed and intensity are levels 1..10.
-- Working examples for real editors are in examples/ (see its READMEs).

local floor, sqrt, sin, exp, fmod, abs = math.floor, math.sqrt, math.sin, math.exp, math.fmod, math.abs
local min, max = math.min, math.max

local M = {}

M.LEVELS = 10
local STRENGTH = { 0.05, 0.09, 0.14, 0.20, 0.27, 0.35, 0.45, 0.57, 0.75, 1.0 }

-- ================================================================ helpers

local function level_index(level)
  level = floor(level)
  if level < 1 then return 1 end
  if level > 10 then return 10 end
  return level
end

local function clamp(v, lo, hi)
  if v < lo then return lo end
  if v > hi then return hi end
  return v
end

-- The spec's round: only ever used on non-negative values.
local function round(v) return floor(v + 0.5) end


--- Intensity 1..10 as a blend strength 0.05..1.
function M.strength(level) return STRENGTH[level_index(level)] end

--- Blend two 0xRRGGBB colours; t is clamped to 0..1.
function M.mix(a, b, t)
  t = clamp(t, 0, 1)
  local out = 0
  for _, unit in ipairs({ 65536, 256, 1 }) do
    local x = floor(a / unit) % 256
    local y = floor(b / unit) % 256
    out = out + round(x + (y - x) * t) * unit
  end
  return out
end
local mix = M.mix

-- hash01: integer-only maths on doubles below 2^53, so every language gets
-- the same bits. fmod (always exact) rather than %, which divides first and
-- can be off by one this close to 2^53.
local P = 67108859
local function hmix(h)
  h = fmod(h, P)
  h = fmod(h * h + 11, P)
  h = fmod(h * 40503 + floor(h / 4093) + 7, P)
  h = fmod(h * h + 23, P)
  return h
end

--- The one random source: a stateless hash of three non-negative integers
--- to [0, 1). seed < 2^31, a < 2^40, b < 2^30.
function M.hash01(seed, a, b)
  return hmix(hmix(hmix(seed) + a) + b * 977 + 1) / P
end
local hash01 = M.hash01

--- A frame to paint into: three flat arrays, one entry per cell.
function M.new_frame() return { ch = {}, fg = {}, bg = {} } end

-- ================================================================ digital rain

M.RAIN_DEFAULT = 0x00ff00
M.RAIN_RAINBOW = 0x01000000 -- Rainbow Rain: a mode, not a colour

-- The 36 Rain Color swatches, row by row (light to dark, 9 hues a row).
M.RAIN_PALETTE = {
  0xffffff, 0xff9a9a, 0xffc48a, 0xfff08a, 0xa6ffb0, 0x9af6ff, 0x9abaff, 0xd2a6ff, 0xffa6e0,
  0xc0c0c0, 0xff3b3b, 0xff8c1a, 0xffe01a, 0x39ff14, 0x1af0ff, 0x3b7bff, 0xa64dff, 0xff4dc4,
  0x8a8a8a, 0xd62020, 0xd96d00, 0xd4b400, 0x1fbf3a, 0x00b8c4, 0x1f5ad6, 0x7a2fd6, 0xd62f9a,
  0x555555, 0x8f1414, 0x914800, 0x8c7700, 0x137a25, 0x00757d, 0x143a8f, 0x4f1d8f, 0x8f1f66,
}
local PALETTE = M.RAIN_PALETTE

local SPEED_RAIN = { 0.10, 0.15, 0.225, 0.30, 0.40, 0.55, 0.70, 0.90, 1.15, 1.55 }
local SLOTS, GONE = 3000, 77 -- 0.95^77 < 2%: the glyph has faded away

-- The characters, 71 in all, each one cell wide:
--   katakana (46): ｦ ｰ ｱ ｲ ｳ ｴ ｵ ｶ ｷ ｸ ｹ ｺ ｻ ｼ ｽ ｾ ｿ ﾀ ﾁ ﾂ ﾃ ﾄ ﾅ ﾆ
--                  ﾇ ﾈ ﾉ ﾊ ﾋ ﾌ ﾍ ﾎ ﾏ ﾐ ﾑ ﾒ ﾓ ﾔ ﾕ ﾖ ﾗ ﾘ ﾙ ﾚ ﾜ ﾝ
--     (U+FF66, then U+FF70 to U+FF9D except U+FF9B ﾛ, which reads as a box)
--   digits (12):   0 1 2 3 4 5 6 7 8 9 Ƨ Ɛ
--   symbols (13):  + - * : = " . < > | ¦ ^ _
-- The pick table (95% katakana, 3 1/3% digits, 1 2/3% symbols), 1-based.
local PICK = {}
do
  local kana = { 0xFF66 } -- ｦ, then ｰ and ｱ to ﾝ, without ﾛ (it reads as a box)
  for c = 0xFF70, 0xFF9D do if c ~= 0xFF9B then kana[#kana + 1] = c end end
  local digits = { 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 0x01A7, 0x0190 } -- 0-9 Ƨ Ɛ
  local symbols = { 43, 45, 42, 58, 61, 34, 46, 60, 62, 124, 0x00A6, 94, 95 } -- + - * : = " . < > | ¦ ^ _
  for i = 0, 2849 do PICK[#PICK + 1] = kana[i % 46 + 1] end
  for i = 0, 99 do PICK[#PICK + 1] = digits[i % 12 + 1] end
  for i = 0, 49 do PICK[#PICK + 1] = symbols[i % 13 + 1] end
end

-- FADE[n + 1] = 0.95^n by repeated multiplication.
local FADE = { 1.0 }
for n = 1, GONE do FADE[n + 1] = FADE[n] * 0.95 end

local Rain = {}
Rain.__index = Rain
M.Rain = Rain

--- A new rain (0 x 0 until resized).
function Rain.new(seed)
  return setmetatable({
    seed = fmod(floor(seed), 2147483648), counter = 0,
    cols = 0, rows = 0,
    drops = {}, hues = {},
    -- Cells in flat arrays; age -1 is empty.
    ch = {}, age = {}, hue = {},
    acc = 0, rained = 0,
  }, Rain)
end

-- The random stream: hash01(seed, n, 7) for n = 0, 1, 2, ...
function Rain:rand()
  local v = hash01(self.seed, self.counter, 7)
  self.counter = self.counter + 1
  return v
end

function Rain:below(k) return floor(self:rand() * k) end

--- Keeps what overlaps; new columns wait for their first stream.
function Rain:resize(cols, rows)
  cols, rows = max(floor(cols), 0), max(floor(rows), 0)
  local ch, age, hue = {}, {}, {}
  for i = 1, cols * rows do ch[i], age[i], hue[i] = 32, -1, 0 end
  for y = 0, min(rows, self.rows) - 1 do
    for x = 0, min(cols, self.cols) - 1 do
      local to, from = y * cols + x + 1, y * self.cols + x + 1
      ch[to], age[to], hue[to] = self.ch[from], self.age[from], self.hue[from]
    end
  end
  -- Columns in order, so the random stream is used the same everywhere.
  local drops, hues = {}, {}
  for x = 0, cols - 1 do
    if x < self.cols then
      local d = self.drops[x + 1]
      drops[x + 1], hues[x + 1] = d < self.rows and d or rows, self.hues[x + 1]
    else
      drops[x + 1], hues[x + 1] = rows, x % 36
    end
  end
  self.ch, self.age, self.hue = ch, age, hue
  self.drops, self.hues = drops, hues
  self.cols, self.rows = cols, rows
end

-- A new stream in column x (1-based): the next colour neither neighbour uses.
function Rain:next_hue(x)
  local left = x > 1 and self.hues[x - 1] or -1
  local right = x < self.cols and self.hues[x + 1] or -1
  local h = self.hues[x]
  repeat h = (h + 1) % 36 until h ~= left and h ~= right
  self.hues[x] = h
end

-- Where a new stream starts: the top at first, later anywhere.
function Rain:entry_row()
  if self.rained < 7.5 then return 0 end
  local above = floor(self.rows / 2)
  return self:below(self.rows + above) - above
end

function Rain:step()
  local age, cols, rows = self.age, self.cols, self.rows
  -- 1. Everything fades; glyphs past 2% are gone.
  for i = 1, cols * rows do
    local a = age[i]
    if a >= 0 then
      a = a + 1
      age[i] = a >= GONE and -1 or a
    end
  end
  -- 2. Every drop lands a glyph and moves down; one past the bottom may
  -- start again.
  for x = 1, cols do
    local d = self.drops[x]
    if d >= 0 and d < rows then
      local i = d * cols + x
      self.ch[i], age[i], self.hue[i] = PICK[self:below(SLOTS) + 1], 0, self.hues[x]
    end
    if d >= rows and self:rand() > 0.975 then
      self.drops[x] = self:entry_row()
      self:next_hue(x)
    else
      self.drops[x] = d + 1
    end
  end
end

--- dt: wall seconds since the last call. Returns true when the rain moved.
function Rain:advance(dt, speed_level)
  self.rained = self.rained + min(dt, 0.25)
  self.acc = self.acc + min(dt, 0.25) * SPEED_RAIN[level_index(speed_level)] * 24
  local n = 0
  while self.acc >= 1 and n < 8 do
    self:step()
    self.acc = self.acc - 1
    n = n + 1
  end
  self.acc = min(self.acc, 1)
  return n > 0
end

--- Fills out (from new_frame). color: 0xRRGGBB or RAIN_RAINBOW.
function Rain:paint(base, color, intensity_level, out)
  local s = M.strength(intensity_level)
  -- The fade is shown in steps of k (fainter settings need fewer shades),
  -- so a glyph changes colour only every k steps.
  local k = clamp(round(3 / sqrt(max(s, 0.01))), 3, 8)
  local och, ofg, obg = out.ch, out.fg, out.bg
  for i = 1, self.cols * self.rows do
    local a, c = self.age[i], nil
    och[i], ofg[i], obg[i] = 32, base, base
    if a >= 0 then
      -- Rainbow Rain: the colour of the stream that left the glyph.
      c = color == M.RAIN_RAINBOW and PALETTE[self.hue[i] % 36 + 1] or color
      if a == 0 then c = mix(c, 0xffffff, 0.5) end -- the head is brighter
      local v = FADE[floor(a / k) * k + 1] * s
      if v >= 0.03 then
        och[i], ofg[i] = self.ch[i], mix(base, c, v)
      end
    end
  end
  for i = self.cols * self.rows + 1, #och do och[i], ofg[i], obg[i] = nil, nil, nil end
end

-- ================================================================ line rule

--- The solid (theme background) span of a line in display columns, given the
--- column of its first visible character and the column just after its last.
--- Background shows outside [from, to).
function M.solid_span(first, last_end)
  return max(first - 3, 0), last_end + 3
end

local WIDE = {
  { 0x1100, 0x115F }, { 0x2E80, 0x303E }, { 0x3041, 0x33FF }, { 0x3400, 0x4DBF }, { 0x4E00, 0x9FFF },
  { 0xA000, 0xA4CF }, { 0xAC00, 0xD7A3 }, { 0xF900, 0xFAFF }, { 0xFE30, 0xFE4F }, { 0xFF00, 0xFF60 },
  { 0xFFE0, 0xFFE6 }, { 0x1F300, 0x1F64F }, { 0x1F900, 0x1F9FF }, { 0x20000, 0x3FFFD },
}

--- Display width of one code point under the spec's simple rule (not tabs).
function M.char_width(c)
  for _, r in ipairs(WIDE) do
    if c >= r[1] and c <= r[2] then return 2 end
  end
  return 1
end

--- Decodes UTF-8 one code point at a time; a bad byte counts as one.
function M.utf8_codes(s)
  local i, n = 1, #s
  return function()
    if i > n then return nil end
    local b = s:byte(i)
    local extra = b >= 0xF0 and 3 or b >= 0xE0 and 2 or b >= 0xC0 and 1 or 0
    local c = extra == 3 and b % 8 or extra == 2 and b % 16 or extra == 1 and b % 32 or b
    local ok = i + extra <= n
    for k = 1, ok and extra or 0 do
      local cb = s:byte(i + k)
      if cb < 0x80 or cb >= 0xC0 then
        ok = false
        break
      end
      c = c * 64 + cb % 64
    end
    if not ok then c, extra = b, 0 end
    i = i + 1 + extra
    return c
  end
end

--- Measures a UTF-8 line (tabs to multiples of tab_width) and gives its solid
--- span (from, to). A blank line gives 0, 0: all background.
function M.line_span(line, tab_width)
  tab_width = max(tab_width or 4, 1)
  local col, first, last_end = 0, nil, 0
  for c in M.utf8_codes(line) do
    local w = c == 9 and tab_width - col % tab_width or M.char_width(c)
    if c ~= 32 and c ~= 9 then
      first = first or col
      last_end = col + w
    end
    col = col + w
  end
  if not first then return 0, 0 end
  return M.solid_span(first, last_end)
end

--- Encodes a code point as UTF-8 (for drawing the glyphs).
function M.utf8_char(c)
  if c < 0x80 then return string.char(c) end
  if c < 0x800 then return string.char(0xC0 + floor(c / 64), 0x80 + c % 64) end
  if c < 0x10000 then
    return string.char(0xE0 + floor(c / 4096), 0x80 + floor(c / 64) % 64, 0x80 + c % 64)
  end
  return string.char(0xF0 + floor(c / 262144), 0x80 + floor(c / 4096) % 64, 0x80 + floor(c / 64) % 64, 0x80 + c % 64)
end

return M
