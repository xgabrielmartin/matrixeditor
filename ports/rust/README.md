# Digital Rain: the Rust port

A crate with no dependencies (`std` only). Add it as a path dependency, or copy `src/lib.rs` into your editor as a module.

```rust
let mut rain = bgcore::Rain::new(seed);
let mut cells = Vec::new();
rain.resize(cols, rows);
if rain.advance(dt, speed) {
    rain.paint(theme_bg, bgcore::RAIN_DEFAULT, intensity, &mut cells); // or RAIN_RAINBOW
}
```

The comment at the top of the core says what your editor must provide and
how one frame goes; `../SPEC.md` has the exact rules.

## Test

`cargo test` runs the golden test.

## Examples

See `examples/`: each folder has a README that says how far that editor's
API lets the background go and whether the example was built and run.
