;;; digital-rain.el --- The Digital Rain background around your text  -*- lexical-binding: t; -*-

;; Copyright (c) 2026 Helsing. MIT license (see ../LICENSE).

;;; Commentary:

;; WHAT THIS NEEDS TO WORK IN EMACS
;;
;; * Emacs 27.1 or newer. Tested on Emacs 31.1, in the terminal
;;   (emacs -nw) and in the Emacs app.
;; * digital-rain-core.el, from the same folder. Nothing to compile and
;;   nothing to install from ELPA.
;; * Colours: the GUI always has 24-bit colour. In a terminal Emacs needs
;;   to know the terminal has it too: run it with COLORTERM=truecolor
;;   (most modern terminals set that already), or the rain is squeezed
;;   into 256 colours.
;; * A monospaced font, as for any terminal-style editing.
;;
;; HOW TO TURN IT ON
;;
;;   (add-to-list 'load-path "/path/to/matrixeditor/ports/elisp")
;;   (require 'digital-rain)
;;   (digital-rain-mode 1)          ; M-x digital-rain-mode toggles it
;;
;; Settings (M-x customize-group RET digital-rain):
;;
;;   (setq digital-rain-color #x00ff00)  ; any #xRRGGBB, or 'rainbow
;;   (setq digital-rain-intensity 10)    ; 1..10
;;   (setq digital-rain-speed 3)         ; 1..10
;;
;; HOW IT DRAWS
;;
;; Emacs has no layer behind its text, so the rain is drawn *around* the
;; text, which is what the line rule asks for anyway. On every frame (24 a
;; second) the selected window gets overlays:
;;
;; * the blank part at the start of a line is shown as rain (a `display'
;;   string of the same width), up to 3 columns before the first character;
;; * after the last character: 3 plain columns, then rain to the window
;;   edge (an `after-string');
;; * blank lines are all rain, and the rows past the end of the buffer are
;;   filled too (an `after-string' at the end of the buffer).
;;
;; The overlays belong to the selected window only (the `window' overlay
;; property), so other windows on the same buffer stay plain. Nothing in
;; the buffer changes: no text, no undo, no modified flag.
;;
;; KNOWN LIMITS
;;
;; * The selected window only.
;; * A line wider than the window, when wrapped, gets rain only at its
;;   start; with `truncate-lines' it gets none after the text.
;; * Trailing spaces and tabs are shown as rain, as the line rule says, so
;;   they are not visible as blanks while the mode is on.
;; * Variable-pitch fonts and text scaling (C-x C-+) break the columns.
;; * In the GUI, glyphs from a fallback font that is not exactly one column
;;   wide are padded (or swapped for a stand-in) so the rain does not wobble;
;;   this needs Emacs 29.1 or newer (`string-pixel-width').
;; * Byte-compile this file and the core: from source they run several
;;   times slower.
;; * Each frame rebuilds a few overlays per visible line; see the README
;;   for what that costs.

;;; Code:

(require 'cl-lib)
(require 'digital-rain-core)

(defgroup digital-rain nil
  "The Digital Rain background around the text."
  :group 'faces)

(defcustom digital-rain-color digital-rain-core-default
  "Rain colour as #xRRGGBB, or the symbol `rainbow' for Rainbow Rain."
  :type '(choice (integer :tag "#xRRGGBB") (const rainbow)))

(defcustom digital-rain-intensity 10
  "How strong the rain is, 1..10."
  :type 'integer)

(defcustom digital-rain-speed 3
  "How fast the rain falls, 1..10."
  :type 'integer)

(defcustom digital-rain-fps 24
  "Frames a second."
  :type 'integer)

(defvar digital-rain--rain nil "The rain (from `digital-rain-core-new').")
(defvar digital-rain--frame nil "The last painted frame.")
(defvar digital-rain--timer nil)
(defvar digital-rain--last nil "Time of the last frame, from `float-time'.")
(defvar digital-rain--overlays nil "Overlays drawn by the last frame.")
(defvar digital-rain--faces (make-hash-table :test 'eql)
  "Face plist for each (fg . bg) colour pair, keyed by fg * 2^25 + bg.")

(defun digital-rain--base ()
  "The theme background as #xRRGGBB, or nil when there is none."
  (let ((bg (face-background 'default nil t)))
    (unless (or (null bg) (member bg '("unspecified-bg" "unspecified")))
      (let ((rgb (color-values bg)))
        (when rgb
          (+ (* (ash (nth 0 rgb) -8) 65536) (* (ash (nth 1 rgb) -8) 256) (ash (nth 2 rgb) -8)))))))

(defun digital-rain--face (fg bg)
  "A face plist for FG on BG (#xRRGGBB); BG nil keeps the terminal's own."
  (let ((key (+ (* fg 33554432) (or bg 16777216))))
    (or (gethash key digital-rain--faces)
        (puthash key (if bg
                         (list :foreground (format "#%06x" fg) :background (format "#%06x" bg))
                       (list :foreground (format "#%06x" fg)))
                 digital-rain--faces))))

(defvar digital-rain--fix nil
  "In the GUI: hash table, glyph -> (STAND-IN . PAD) for glyphs the font
does not draw exactly one column wide; nil when all fit (or in a terminal).")
(defvar digital-rain--row-height nil
  "In the GUI: the pixel height of a row holding the tallest glyph, when a
fallback font makes it taller than plain text; nil otherwise. Every row
gets at least this height, so rows do not grow and shrink as glyphs come
and go (on Linux the CJK fallback for the katakana is taller than DejaVu).")
(defvar digital-rain--fix-font nil "The font `digital-rain--fix' was made for.")

(defconst digital-rain--stand-ins nil
  "Stand-ins to try, in order, for a glyph wider than one column.")

(defun digital-rain--check-glyphs (win)
  "In the GUI, measure every glyph once per font.
Emacs takes a character the default font lacks from another font, at that
font's own width: with Menlo on macOS the katakana are a pixel narrower
than a column and some symbols a pixel wider. Left alone, a row's
cells would drift sideways as its glyphs change, so the background would
wobble (or wrap). A narrow glyph gets a thin pad after it; a wide one is
swapped for a stand-in that fits."
  (let ((frame (window-frame win)))
    (if (not (and (display-graphic-p frame) (fboundp 'string-pixel-width)))
        (setq digital-rain--fix nil digital-rain--fix-font nil digital-rain--row-height nil)
      (let ((font (face-font 'default frame)))
        (unless (equal font digital-rain--fix-font)
          (setq digital-rain--fix-font font
                digital-rain--fix (make-hash-table :test 'eql))
          (with-selected-frame frame
            (let ((cw (frame-char-width frame)))
              (dolist (c (delete-dups (append digital-rain-core--pick nil)))
                (let ((w (string-pixel-width (string c))) (use c))
                  (when (> w cw)
                    (setq use (or (cl-find-if (lambda (r) (<= (string-pixel-width (string r)) cw))
                                              (alist-get c digital-rain--stand-ins))
                                  ?.)
                          w (string-pixel-width (string use))))
                  (unless (and (eq use c) (= w cw))
                    (puthash c (cons use (- cw w)) digital-rain--fix))))
              (when (= (hash-table-count digital-rain--fix) 0)
                (setq digital-rain--fix nil))
              (setq digital-rain--row-height
                    (when (fboundp 'buffer-text-pixel-size)
                      (let ((plain (with-temp-buffer
                                     (insert "x")
                                     (cdr (buffer-text-pixel-size nil win))))
                            (tall (with-temp-buffer
                                    (dolist (c (delete-dups (append digital-rain-core--pick nil)))
                                      (let ((f (and digital-rain--fix (gethash c digital-rain--fix))))
                                        (insert (if f (car f) c))))
                                    (cdr (buffer-text-pixel-size nil win)))))
                        (and (> tall plain) tall)))))))))))

(defun digital-rain--fit (s inline)
  "S with every glyph made exactly one column wide.
See `digital-rain--check-glyphs'.
Returns (STRING . PAD). With INLINE, each narrow glyph is followed by a
thin space and PAD is 0 (for an `after-string'). Without it the pads are
added up in PAD for the caller to put after the string: a `display' string
cannot hold `display' properties of its own."
  (if (null digital-rain--fix)
      (cons s 0)
    (let ((parts '()) (pad 0) (n (length s)) (start 0) (i 0))
      (while (< i n)
        (let ((fix (gethash (aref s i) digital-rain--fix)))
          (when fix
            ;; A new string, not `aset': a stand-in may take more bytes.
            (let ((ch (if (eq (car fix) (aref s i))
                          (substring s i (1+ i))
                        (apply #'propertize (string (car fix)) (text-properties-at i s)))))
              (push (substring s start i) parts)
              (push ch parts)
              (setq start (1+ i))
              (when (> (cdr fix) 0)
                (if inline
                    (push (apply #'propertize " " 'display (list 'space :width (list (cdr fix)))
                                 (text-properties-at i s))
                          parts)
                  (setq pad (+ pad (cdr fix))))))))
        (setq i (1+ i)))
      (push (substring s start) parts)
      (cons (apply #'concat (nreverse parts)) pad))))

(defun digital-rain--row (y from to see-through)
  "Rain for columns [FROM, TO) of row Y of the frame, as a propertized string."
  (let* ((cols (digital-rain-core-cols digital-rain--rain))
         (rows (digital-rain-core-rows digital-rain--rain))
         (from (max from 0)) (to (min to cols)))
    (if (or (>= y rows) (>= from to))
        (make-string (max 0 (- to from)) ?\s)
      (let* ((ch (nth 0 digital-rain--frame)) (fg (nth 1 digital-rain--frame))
             (bg (nth 2 digital-rain--frame))
             (base (* y cols))
             (s (concat (cl-subseq ch (+ base from) (+ base to))))
             (run 0))
        ;; One face per run of cells with the same colours. A blank cell
        ;; has no visible foreground, so it joins whatever run it is in:
        ;; fewer runs means far less drawing, above all in the Emacs app.
        (while (< run (- to from))
          (let* ((i (+ base from run))
                 (blank (= (aref ch i) 32))
                 (f (aref fg i)) (b (aref bg i))
                 (end (1+ run)))
            (while (and (< end (- to from))
                        (let ((j (+ base from end)))
                          (and (= (aref bg j) b)
                               (cond ((= (aref ch j) 32))
                                     (blank (setq blank nil f (aref fg j)))
                                     (t (= (aref fg j) f))))))
              (setq end (1+ end)))
            (put-text-property run end 'face (digital-rain--face f (unless see-through b)) s)
            (setq run end)))
        s))))

(defvar digital-rain--spare nil "Overlays of the last frame not reused yet.")

(defun digital-rain--overlay (win beg end display after &optional height)
  "An overlay from BEG to END in WIN: DISPLAY, AFTER, HEIGHT.
DISPLAY is shown in place of the text and AFTER after it (either may be
nil); HEIGHT is its `line-height'. Overlays of the last frame are
reused, and one that would not change is not touched at all, so Emacs
can keep its screen line as it is."
  (let ((o (pop digital-rain--spare)))
    (cond
     ((and o (eq (overlay-buffer o) (current-buffer))
           (= (overlay-start o) beg) (= (overlay-end o) end)
           (eq (overlay-get o 'window) win)
           (equal-including-properties (overlay-get o 'display) display)
           (equal-including-properties (overlay-get o 'after-string) after)
           (eql (overlay-get o 'line-height) height)))
     (t
      (if o
          (move-overlay o beg end (current-buffer))
        (setq o (make-overlay beg end nil t nil))
        (overlay-put o 'digital-rain t))
      (overlay-put o 'window win)
      (overlay-put o 'display display)
      (overlay-put o 'after-string after)
      (overlay-put o 'line-height height)))
    (push o digital-rain--overlays)
    o))

(defun digital-rain--clear ()
  "Delete every overlay of the last frame."
  (mapc #'delete-overlay digital-rain--overlays)
  (mapc #'delete-overlay digital-rain--spare)
  (setq digital-rain--overlays nil digital-rain--spare nil))

(defun digital-rain--cover (win beg end col from y see-through)
  "Show the blanks BEG..END of WIN, which start at column COL, as rain up to
column FROM and as plain blanks after it (the margin before the text).
One overlay per character: Emacs moves point out of a `display' string
that spans several characters, which would make the cursor jump over the
indentation, but it never needs to for a single character."
  (let ((p beg))
    (while (< p end)
      (let* ((next (if (eq (char-after p) ?\t) (* (1+ (/ col tab-width)) tab-width) (1+ col)))
             (rain-end (max col (min next from))))
        (let ((fit (digital-rain--fit (concat (digital-rain--row y col rain-end see-through)
                                      (make-string (- next rain-end) ?\s))
                              nil)))
          (digital-rain--overlay win p (1+ p) (car fit)
                      (when (> (cdr fit) 0)
                        (propertize " " 'display (list 'space :width (list (cdr fit)))))))
        (setq col next p (1+ p))))))

(defun digital-rain--hide (win beg end)
  "Hide the blanks BEG..END of WIN (trailing blanks: the rain shows there),
one character at a time for the same reason as in `digital-rain--cover'."
  (let ((p beg))
    (while (< p end)
      (digital-rain--overlay win p (1+ p) "" nil)
      (setq p (1+ p)))))

(defun digital-rain--draw (win)
  "Overlays for every visible row of WIN, reusing the last frame's."
  (setq digital-rain--spare (nreverse digital-rain--overlays) digital-rain--overlays nil)
  (digital-rain--draw-rows win)
  (mapc #'delete-overlay digital-rain--spare)
  (setq digital-rain--spare nil))

(defun digital-rain--draw-rows (win)
  "Overlays for every visible row of WIN."
  (with-current-buffer (window-buffer win)
    (save-excursion
      (let* ((width (window-max-chars-per-line win))
             (height (window-body-height win))
             (hscroll (window-hscroll win))
             (see-through (null (digital-rain--base)))
             (y 0))
        (goto-char (window-start win))
        (while (< y height)
          (let* ((bol (line-beginning-position)) (eol (line-end-position))
                 (text-start (progn (skip-chars-forward " \t" eol) (point)))
                 (first (current-column))
                 (text-end (progn (goto-char eol) (skip-chars-backward " \t" text-start) (point)))
                 (end (current-column))
                 (last-line (= eol (point-max)))
                 ;; Screen rows this line takes (more than 1 when it wraps).
                 (lines (if (or truncate-lines (< end width)) 1
                          (max 1 (count-screen-lines bol eol nil win))))
                 (tail nil))
            (if (= text-start eol)
                ;; Blank: rain over the whole row.
                (progn
                  (digital-rain--hide win bol eol)
                  (setq tail (digital-rain--row y hscroll (+ hscroll width) see-through)))
              (let ((from (max (- first 3) 0)) (to (+ end 3)))
                ;; The blank start of the line, up to 3 columns before the text.
                (when (and (= hscroll 0) (> from 0))
                  (digital-rain--cover win bol text-start 0 from y see-through))
                ;; After the text: trailing blanks as rain, 3 plain columns, rain.
                (when (and (= lines 1) (< (- to hscroll) width))
                  (digital-rain--hide win text-end eol)
                  (setq tail (concat (make-string 3 ?\s)
                                     (digital-rain--row y to (+ hscroll width) see-through))))))
            (setq y (+ y lines))
            ;; Past the end of the buffer: whole rows of rain.
            (when last-line
              (let ((rows '()))
                (while (< y height)
                  (push (digital-rain--row y hscroll (+ hscroll width) see-through) rows)
                  (setq y (1+ y)))
                (when rows
                  (let ((nl (if digital-rain--row-height
                                (propertize "\n" 'line-height digital-rain--row-height)
                              "\n")))
                    (setq tail (concat (or tail "") nl
                                       (mapconcat #'identity (nreverse rows) nl)))))))
            (when tail
              ;; The cursor stays at the end of the line, before the rain.
              (when (> (length tail) 0) (put-text-property 0 1 'cursor t tail))
              (digital-rain--overlay win eol eol nil (car (digital-rain--fit tail t))))
            ;; Every row as tall as a row of glyphs (see `digital-rain--row-height').
            (when (and digital-rain--row-height (not last-line))
              (digital-rain--overlay win eol (1+ eol) nil nil digital-rain--row-height))
            (if last-line (setq y height) (goto-char (1+ eol)))))))))

(defun digital-rain--window ()
  "The window to draw in: the selected one, or the one the minibuffer is for."
  (let ((w (selected-window)))
    (if (window-minibuffer-p w) (minibuffer-selected-window) w)))

(defun digital-rain--tick (&optional redraw-only)
  "Advance the rain and redraw; with REDRAW-ONLY, just redraw.
Non-nil when something was drawn."
  (let ((win (digital-rain--window)))
    (when (and win (window-live-p win) digital-rain--rain)
      (let* ((now (float-time))
             (dt (if digital-rain--last (- now digital-rain--last) 0.0))
             (cols (window-max-chars-per-line win))
             (rows (window-body-height win))
             (moved redraw-only))
        (unless redraw-only
          (setq digital-rain--last now)
          (setq moved (digital-rain-core-advance digital-rain--rain dt digital-rain-speed)))
        (unless (and (= cols (digital-rain-core-cols digital-rain--rain))
                     (= rows (digital-rain-core-rows digital-rain--rain)))
          (digital-rain-core-resize digital-rain--rain cols rows)
          (setq moved t))
        (when moved
          (digital-rain-core-paint digital-rain--rain (or (digital-rain--base) 0)
                                   (if (eq digital-rain-color 'rainbow) digital-rain-core-rainbow
                                     digital-rain-color)
                                   digital-rain-intensity digital-rain--frame)
          (digital-rain--check-glyphs win)
          (digital-rain--draw win))
        moved))))

(defun digital-rain--after-command ()
  "Redraw at once after each command, so the rain follows edits and scrolling."
  (condition-case err
      (digital-rain--tick t)
    (error (message "digital-rain: %S" err))))

(defvar digital-rain-mode)

(defvar digital-rain--busy 0.0
  "Seconds the last frame took to compute and show (Lisp plus redisplay).")

(defun digital-rain--on-timer ()
  "Draw a frame, then schedule the next one.
The next frame waits at least as long as this one took, so the rain never
takes more than about half of Emacs's time, however slow the display is
(the Emacs app redraws far more slowly than a terminal). A frame is
skipped while keys are waiting, so typing always comes first."
  (setq digital-rain--timer nil)
  (when digital-rain-mode
    (let ((start (float-time)))
      (unless (input-pending-p)
        (condition-case err
            (when (digital-rain--tick) (redisplay))
          (error (message "digital-rain: %S" err))))
      (setq digital-rain--busy (- (float-time) start))
      (setq digital-rain--timer
            (run-with-timer (max (/ 1.0 digital-rain-fps) digital-rain--busy) nil
                            #'digital-rain--on-timer)))))

;;;###autoload
(define-minor-mode digital-rain-mode
  "The Digital Rain background around the text of the selected window."
  :global t
  :lighter nil
  (when digital-rain--timer
    (cancel-timer digital-rain--timer)
    (setq digital-rain--timer nil))
  (remove-hook 'post-command-hook #'digital-rain--after-command)
  (digital-rain--clear)
  (clrhash digital-rain--faces)
  (when digital-rain-mode
    (setq digital-rain--rain (digital-rain-core-new (random 2147483647))
          digital-rain--frame (digital-rain-core-new-frame)
          digital-rain--last nil
          digital-rain--timer (run-with-timer 0 nil #'digital-rain--on-timer))
    (add-hook 'post-command-hook #'digital-rain--after-command)))

(provide 'digital-rain)
;;; digital-rain.el ends here
