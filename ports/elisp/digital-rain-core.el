;;; digital-rain-core.el --- The Digital Rain background, as pure Emacs Lisp  -*- lexical-binding: t; -*-

;; Copyright (c) 2026 Helsing. MIT license (see ../LICENSE).

;;; Commentary:

;; WHAT THIS FILE NEEDS TO WORK IN EMACS
;;
;; * Emacs 27.1 or newer, and cl-lib (which ships with Emacs). Tested on
;;   Emacs 31.1.
;; * Nothing to compile: no modules, no packages from ELPA. It runs in
;;   terminal Emacs (emacs -nw) and in the GUI alike, and in batch mode
;;   (that is how the golden test runs).
;; * This file only computes frames; it draws nothing. `digital-rain.el'
;;   is the minor mode that puts the rain on the screen.
;;
;; WHAT IT DOES
;;
;; Each frame it fills one cell per position of a COLS x ROWS grid: a
;; character and two #xRRGGBB colours, saying what goes *behind* the text.
;; `digital-rain-core-line-span' says which columns of a line the editor
;; keeps for its own text (the line rule); everything else is background.
;; The rules are in ../SPEC.md, and ../elisp/test-golden.el checks this file
;; against the same golden frames as the C, C++, Lua and Rust ports.
;;
;; USE
;;
;;   (let ((rain (digital-rain-core-new seed)))
;;     (digital-rain-core-resize rain cols rows)
;;     ;; every 1/24 s:
;;     (when (digital-rain-core-advance rain dt speed)          ; t: it moved
;;       (digital-rain-core-paint rain base color intensity frame)))
;;
;; FRAME is from `digital-rain-core-new-frame': three vectors CH, FG and
;; BG, indexed by y * cols + x.  BASE is the theme background as #xRRGGBB;
;; COLOR is a #xRRGGBB rain colour or `digital-rain-core-rainbow'; speed
;; and intensity are levels 1..10.
;;
;; All arithmetic follows the spec in IEEE doubles (Emacs floats) and exact
;; integers, so the frames match the other ports bit for bit.

;;; Code:

(require 'cl-lib)

(defconst digital-rain-core-default #x00ff00 "The rain colour as installed.")
(defconst digital-rain-core-rainbow #x01000000 "Rainbow Rain: a mode, not a colour.")

(defconst digital-rain-core-palette
  [#xffffff #xff9a9a #xffc48a #xfff08a #xa6ffb0 #x9af6ff #x9abaff #xd2a6ff #xffa6e0
   #xc0c0c0 #xff3b3b #xff8c1a #xffe01a #x39ff14 #x1af0ff #x3b7bff #xa64dff #xff4dc4
   #x8a8a8a #xd62020 #xd96d00 #xd4b400 #x1fbf3a #x00b8c4 #x1f5ad6 #x7a2fd6 #xd62f9a
   #x555555 #x8f1414 #x914800 #x8c7700 #x137a25 #x00757d #x143a8f #x4f1d8f #x8f1f66]
  "The 36 Rain Color swatches, row by row (light to dark, 9 hues a row).")

;; ================================================================ helpers

(defconst digital-rain-core--strength [0.05 0.09 0.14 0.20 0.27 0.35 0.45 0.57 0.75 1.0])

(defun digital-rain-core--level (level)
  "LEVEL clamped to 1..10, as a 0-based index."
  (1- (max 1 (min 10 (floor level)))))

(defun digital-rain-core-strength (level)
  "Intensity LEVEL 1..10 as a blend strength 0.05..1."
  (aref digital-rain-core--strength (digital-rain-core--level level)))

(defun digital-rain-core--round (v)
  "The spec's round: floor (V + 0.5); only used on non-negative values."
  (floor (+ v 0.5)))

(defun digital-rain-core-mix (a b tt)
  "Blend #xRRGGBB colours A and B; TT is clamped to 0..1."
  (let ((tt (max 0.0 (min 1.0 (float tt))))
        (out 0))
    (dolist (shift '(16 8 0) out)
      (let ((x (logand (ash a (- shift)) 255))
            (y (logand (ash b (- shift)) 255)))
        (setq out (+ out (ash (digital-rain-core--round (+ x (* (float (- y x)) tt))) shift)))))))

(defconst digital-rain-core--p 67108859)

(defun digital-rain-core--hmix (h)
  (let ((p digital-rain-core--p))
    (setq h (mod h p))
    (setq h (mod (+ (* h h) 11) p))
    (setq h (mod (+ (* h 40503) (/ h 4093) 7) p))
    (mod (+ (* h h) 23) p)))

(defun digital-rain-core-hash01 (seed a b)
  "The one random source: SEED, A and B (non-negative integers) to [0, 1)."
  (/ (float (digital-rain-core--hmix
             (+ (digital-rain-core--hmix (+ (digital-rain-core--hmix seed) a)) (* b 977) 1)))
     digital-rain-core--p))

(defun digital-rain-core-new-frame ()
  "A frame to paint into: (CH FG BG) vectors, filled by the paint call."
  (list (make-vector 0 32) (make-vector 0 0) (make-vector 0 0)))

;; ================================================================ digital rain

(defconst digital-rain-core--speed [0.10 0.15 0.225 0.30 0.40 0.55 0.70 0.90 1.15 1.55])
(defconst digital-rain-core--slots 3000)
(defconst digital-rain-core--gone 77 "0.95^77 < 2%: the glyph has faded away.")

;; The characters, 71 in all, each one cell wide:
;;   katakana (46): ｦ ｰ ｱ ｲ ｳ ｴ ｵ ｶ ｷ ｸ ｹ ｺ ｻ ｼ ｽ ｾ ｿ ﾀ ﾁ ﾂ ﾃ ﾄ ﾅ ﾆ
;;                  ﾇ ﾈ ﾉ ﾊ ﾋ ﾌ ﾍ ﾎ ﾏ ﾐ ﾑ ﾒ ﾓ ﾔ ﾕ ﾖ ﾗ ﾘ ﾙ ﾚ ﾜ ﾝ
;;     (U+FF66, then U+FF70 to U+FF9D except U+FF9B ﾛ, which reads as a box)
;;   digits (12):   0 1 2 3 4 5 6 7 8 9 Ƨ Ɛ
;;   symbols (13):  + - * : = " . < > | ¦ ^ _
(defconst digital-rain-core--pick
  ;; ｦ, then ｰ and ｱ to ﾝ, without ﾛ (it reads as a box).
  (let ((kana (vconcat (list #xFF66) (delq #xFF9B (number-sequence #xFF70 #xFF9D))))
        (digits (vconcat (number-sequence ?0 ?9) (list #x01A7 #x0190)))     ; 0-9 Ƨ Ɛ
        (symbols (vector ?+ ?- ?* ?: ?= ?\" ?. ?< ?> ?| #x00A6 ?^ ?_))
        (out '()))
    (dotimes (i 2850) (push (aref kana (% i 46)) out))
    (dotimes (i 100) (push (aref digits (% i 12)) out))
    (dotimes (i 50) (push (aref symbols (% i 13)) out))
    (vconcat (nreverse out)))
  "The pick table: 95% katakana, 3 1/3% digits, 1 2/3% symbols.")

(defconst digital-rain-core--fade
  (let ((v (make-vector (1+ digital-rain-core--gone) 1.0)))
    (dotimes (n digital-rain-core--gone)
      (aset v (1+ n) (* (aref v n) 0.95)))
    v)
  "FADE[n] = 0.95^n, by repeated multiplication.")

(cl-defstruct (digital-rain-core (:constructor digital-rain-core--make))
  seed (counter 0) (cols 0) (rows 0)
  (drops (make-vector 0 0)) (hues (make-vector 0 0))
  ;; Cells: age -1 is empty.
  (ch (make-vector 0 32)) (age (make-vector 0 -1)) (hue (make-vector 0 0))
  (acc 0.0) (rained 0.0))

(defun digital-rain-core-new (seed)
  "A new rain from SEED (0 x 0 until resized)."
  (digital-rain-core--make :seed (mod (floor seed) 2147483648)))

(defun digital-rain-core--rand (r)
  "The random stream: hash01(seed, n, 7) for n = 0, 1, 2, ..."
  (prog1 (digital-rain-core-hash01 (digital-rain-core-seed r) (digital-rain-core-counter r) 7)
    (cl-incf (digital-rain-core-counter r))))

(defun digital-rain-core--below (r k)
  (floor (* (digital-rain-core--rand r) k)))

(defun digital-rain-core-resize (r cols rows)
  "Resize R to COLS x ROWS, keeping what overlaps."
  (let* ((cols (max 0 (floor cols))) (rows (max 0 (floor rows)))
         (ocols (digital-rain-core-cols r)) (orows (digital-rain-core-rows r))
         (n (* cols rows))
         (ch (make-vector n 32)) (age (make-vector n -1)) (hue (make-vector n 0))
         (drops (make-vector cols 0)) (hues (make-vector cols 0)))
    (dotimes (y (min rows orows))
      (dotimes (x (min cols ocols))
        (let ((to (+ (* y cols) x)) (from (+ (* y ocols) x)))
          (aset ch to (aref (digital-rain-core-ch r) from))
          (aset age to (aref (digital-rain-core-age r) from))
          (aset hue to (aref (digital-rain-core-hue r) from)))))
    ;; Columns in order, so the random stream is used the same everywhere.
    (dotimes (x cols)
      (if (< x ocols)
          (progn (let ((d (aref (digital-rain-core-drops r) x)))
                   (aset drops x (if (< d orows) d rows)))
                 (aset hues x (aref (digital-rain-core-hues r) x)))
        (aset drops x rows)
        (aset hues x (% x 36))))
    (setf (digital-rain-core-ch r) ch (digital-rain-core-age r) age (digital-rain-core-hue r) hue
          (digital-rain-core-drops r) drops (digital-rain-core-hues r) hues
          (digital-rain-core-cols r) cols (digital-rain-core-rows r) rows)))

(defun digital-rain-core--next-hue (r x)
  "A new stream in column X: the next colour neither neighbour uses."
  (let* ((hues (digital-rain-core-hues r))
         (left (if (> x 0) (aref hues (1- x)) -1))
         (right (if (< x (1- (digital-rain-core-cols r))) (aref hues (1+ x)) -1))
         (h (aref hues x)))
    (setq h (% (1+ h) 36))
    (while (or (= h left) (= h right))
      (setq h (% (1+ h) 36)))
    (aset hues x h)))

(defun digital-rain-core--entry-row (r)
  "Where a new stream starts: the top at first, later anywhere."
  (if (< (digital-rain-core-rained r) 7.5)
      0
    (let* ((rows (digital-rain-core-rows r)) (above (/ rows 2)))
      (- (digital-rain-core--below r (+ rows above)) above))))

(defun digital-rain-core--step (r)
  (let* ((age (digital-rain-core-age r)) (cols (digital-rain-core-cols r))
         (rows (digital-rain-core-rows r)) (drops (digital-rain-core-drops r))
         (gone digital-rain-core--gone))
    ;; 1. Everything fades; glyphs past 2% are gone.
    (dotimes (i (* cols rows))
      (let ((a (aref age i)))
        (when (>= a 0)
          (setq a (1+ a))
          (aset age i (if (>= a gone) -1 a)))))
    ;; 2. Every drop lands a glyph and moves down; one past the bottom may
    ;; start again.
    (dotimes (x cols)
      (let ((d (aref drops x)))
        (when (and (>= d 0) (< d rows))
          (let ((i (+ (* d cols) x)))
            (aset (digital-rain-core-ch r) i
                  (aref digital-rain-core--pick (digital-rain-core--below r digital-rain-core--slots)))
            (aset age i 0)
            (aset (digital-rain-core-hue r) i (aref (digital-rain-core-hues r) x))))
        (if (and (>= d rows) (> (digital-rain-core--rand r) 0.975))
            (progn (aset drops x (digital-rain-core--entry-row r)) (digital-rain-core--next-hue r x))
          (aset drops x (1+ d)))))))

(defun digital-rain-core-advance (r dt speed-level)
  "Advance R by DT wall seconds at SPEED-LEVEL 1..10. Non-nil if it moved."
  (let ((n 0))
    (cl-incf (digital-rain-core-rained r) (min (float dt) 0.25))
    (setf (digital-rain-core-acc r)
          (+ (digital-rain-core-acc r)
             (* (min (float dt) 0.25)
                (aref digital-rain-core--speed (digital-rain-core--level speed-level))
                24)))
    (while (and (>= (digital-rain-core-acc r) 1) (< n 8))
      (digital-rain-core--step r)
      (setf (digital-rain-core-acc r) (- (digital-rain-core-acc r) 1))
      (setq n (1+ n)))
    (setf (digital-rain-core-acc r) (min (digital-rain-core-acc r) 1.0))
    (> n 0)))

(defun digital-rain-core-paint (r base color intensity-level frame)
  "Paint R into FRAME. BASE: theme background; COLOR: #xRRGGBB or rainbow."
  (let* ((s (digital-rain-core-strength intensity-level))
         ;; The fade is shown in steps of k (fainter settings need fewer
         ;; shades), so a glyph changes colour only every k steps.
         (k (max 3 (min 8 (digital-rain-core--round (/ 3 (sqrt (max s 0.01)))))))
         (n (* (digital-rain-core-cols r) (digital-rain-core-rows r)))
         (och (car frame)) (ofg (nth 1 frame)) (obg (nth 2 frame))
         (age (digital-rain-core-age r)))
    (unless (= (length och) n)
      (setq och (make-vector n 32) ofg (make-vector n 0) obg (make-vector n 0))
      (setcar frame och) (setcar (cdr frame) ofg) (setcar (cddr frame) obg))
    (dotimes (i n)
      (let ((a (aref age i)))
        (aset och i 32) (aset ofg i base) (aset obg i base)
        (when (>= a 0)
          (let* ((c (if (= color digital-rain-core-rainbow)
                        ;; Rainbow Rain: the colour of the stream that left it.
                        (aref digital-rain-core-palette (% (aref (digital-rain-core-hue r) i) 36))
                      color))
                 (c (if (= a 0) (digital-rain-core-mix c #xffffff 0.5) c)) ; brighter head
                 (v (* (aref digital-rain-core--fade (* (/ a k) k)) s)))
            (when (>= v 0.03)
              (aset och i (aref (digital-rain-core-ch r) i))
              (aset ofg i (digital-rain-core-mix base c v)))))))
    frame))

;; ================================================================ line rule

(defun digital-rain-core-solid-span (first end)
  "The solid span [FROM, TO) of a line whose text runs from column FIRST to
column END (just after its last character). Background shows outside it."
  (cons (max (- first 3) 0) (+ end 3)))

(defconst digital-rain-core--wide
  '((#x1100 . #x115F) (#x2E80 . #x303E) (#x3041 . #x33FF) (#x3400 . #x4DBF) (#x4E00 . #x9FFF)
    (#xA000 . #xA4CF) (#xAC00 . #xD7A3) (#xF900 . #xFAFF) (#xFE30 . #xFE4F) (#xFF00 . #xFF60)
    (#xFFE0 . #xFFE6) (#x1F300 . #x1F64F) (#x1F900 . #x1F9FF) (#x20000 . #x3FFFD)))

(defun digital-rain-core-char-width (c)
  "Display width of character C under the spec's simple rule (not tabs)."
  (if (cl-some (lambda (r) (and (>= c (car r)) (<= c (cdr r)))) digital-rain-core--wide) 2 1))

(defun digital-rain-core-line-span (line width)
  "The solid span (FROM . TO) of string LINE, tabs every WIDTH columns.
A blank line gives (0 . 0). Inside Emacs, prefer `current-column'
and `digital-rain-core-solid-span'."
  (let ((tw (max (or width 4) 1)) (col 0) (first nil) (end 0))
    (dolist (c (string-to-list line))
      (let ((w (if (= c ?\t) (- tw (% col tw)) (digital-rain-core-char-width c))))
        (unless (memq c '(?\s ?\t))
          (unless first (setq first col))
          (setq end (+ col w)))
        (setq col (+ col w))))
    (if first (digital-rain-core-solid-span first end) (cons 0 0))))

(provide 'digital-rain-core)
;;; digital-rain-core.el ends here
