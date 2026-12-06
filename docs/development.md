# Development

The workspace uses Rust edition 2024 with MSRV 1.100 and the rolling nightly toolchain. Cargo uses the host target by default, so normal builds work directly on Windows and Linux; release automation selects each supported target explicitly. x86-64 builds use `target-cpu=x86-64-v3`, while ARM64 builds use the generic AArch64 ARMv8-A baseline. Optimized builds use the portable `abort` panic strategy without rebuilding the standard library.

The interface is iced 0.14.0, pinned exactly, with the `advanced`, `advanced-shaping`, `crisp`, `web-colors` and `wgpu` features everywhere, `thread-pool`, `tiny-skia`, `wayland` and `x11` on native targets, and `webgl` on wasm32. The `desktop` feature (default) builds the window, importer and command line; the `web` feature builds the browser package on wasm32; the non-default `font-tool` feature adds the maintainer-only `fonts` subcommand and the font subsetting crates it needs, which ordinary builds and the released executable leave out. `cargo check --no-default-features` builds only the data core, without iced. On Linux, winit loads the X11, Wayland and xkbcommon libraries at run time, so a window needs them installed but compiling does not need their headers; the wgpu renderer needs a Vulkan or OpenGL driver, and when no GPU adapter exists the software renderer takes over. The interface code lives in `src/app/`; `docs/design/fe/layout.md` and `docs/design/fe/host-protocol.md` define the layout and the frame protocol.

Run development verification with:

```text
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features font-tool -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown --no-default-features --features web -- -D warnings
cargo test --locked --all-targets --features font-tool
cargo doc --locked --no-deps
cargo package --list
cargo publish --dry-run --locked
```

The wasm32 commands use the target features from `.cargo/config.toml` and need no extra flags. Interface tests drive the application with iced's headless `Simulator` (`iced_test`, native targets only), and the interface text catalogs, the font coverage and the language packs have their own parity and validation tests. Tests that need the unavailable game installation, generated fonts or optimized builds are ignored by default.

The browser target renders with wgpu into a canvas that iced creates in place of the `canvas` placeholder of `web/index.html`, which also hosts the frame protocol and the DOM search field. Build an unoptimized development package with:

```text
wasm-pack build --dev --target web --out-dir web/pkg --no-pack --no-typescript -- --locked --no-default-features --features web
```

This writes ignored JavaScript and WebAssembly output to `web/pkg/`. Serve the repository root over HTTP and open `/web/`; browser ES module loading does not work from a `file://` URL. Opened directly, the page runs standalone with built-in colours and English text. Language packs and font packs are fetched from `lang/` and `fonts/` next to `index.html`, so serve copies of `assets/lang/*.bitcode.zst` and `assets/fonts/*.ttf` there to test them; without them the application keeps English game text and the embedded fonts. The browser needs WebGPU or WebGL 2. Production builds use Rust `-O3`, one codegen unit, SIMD128, and standardized post-MVP WebAssembly instructions. Binaryen then runs `-Oz`. The release profile also asks for fat LTO, but the browser package does not get it: Cargo runs LTO for a target only when every one of its crate types supports it, and the library target that wasm-pack builds lists `rlib` beside `cdylib`. With `lto = "fat"`, Cargo 1.102 passes `-C lto=fat` to a library whose only crate type is `cdylib` and no LTO flag at all to one that lists both, so the sizes and timings below are for a package linked without LTO; the desktop executable is a `bin` target and is linked with it. Building the package from a `cdylib`-only target is an open change that needs an optimized build to measure. The following comparison was measured on the previous interface with the same data scans: an Edge comparison against `-O3` measured 567.6 ms versus 577.1 ms median for 500 real indexed filter scans with identical checksums. The `-Oz` artifact was 204,764 bytes smaller raw and 8,212 bytes smaller after fast gzip, so it was both faster and smaller in the measured workload. On 2026-11-24 with the EU5 1.4.8 bundles, the optimized package of this interface was 9,424,033 bytes raw and 5,475,890 bytes after `gzip -9`, against 14,255,248 and 8,284,184 bytes for the previous interface built from the same data; language packs and script fonts are separate files that are fetched only when needed. That package embedded the 2,232,182-byte index; the index is 916,845 bytes smaller since, and the package has not been rebuilt and measured with it. Served locally and rendered through WebGL 2 in headless Chromium, the standalone page had its data loaded and the search field shown 178 to 196 ms after navigation started. The host page requests the module before it probes for a renderer, so the download overlaps the probe. Measured on 2026-12-06 in headless Chrome 158 with a development package served at 24 MB/s (a 1.9 s download), the exports became callable 1.89 s after the script started instead of 1.96 to 2.00 s on the WebGL 2 path, and 3.05 s instead of 4.90 s when the adapter request never resolved and the probe ran into its 3 s limit. The saving is the smaller of the probe time and the download time; a hardware WebGPU adapter was not available for this measurement. Browser decoding uses bounded pure Rust zstd, avoiding a C cross-compiler. It accepts the 128 MiB window that the streamed level-22 location and index frames declare, grows its history buffer only as output arrives, and stops at each bundle's expanded limit from [data format](data-format.md#size-limits).

Do not run a release build as part of routine implementation. Parser tests use synthetic fixtures. The ignored imported-data check (`cargo test --locked --test real_data verifies_reference_install_import -- --ignored`) reads the committed `assets/eu5-locations.bitcode.zst`, or the bundle named by `EU5_DATA_FILE`; it does not access Steam. Timing tests read the committed bundles. Fonts and language packs are generated, not committed by hand: the import writes the packs, and the `fonts` subcommand (`cargo run --locked --features font-tool -- fonts --source-dir <directory>`) builds the font files from local source fonts and records their source version and SHA-256. Licence texts for the shipped fonts and iced are in `assets/licenses/`. The non-default `web-benchmark` feature exports bounded real-data queries used for WebAssembly optimizer comparisons; it is absent from normal browser packages.

## GitHub automation

`CI` runs formatting, Clippy, tests, documentation, and source-package verification on Windows. A separate matrix compile-checks native x86-64 and ARM64 targets on Windows, Linux, and macOS. Linux jobs install the xkbcommon, Wayland and X11 development packages for winit. The quality job also checks the data core with `--no-default-features`. A WASM job runs target-specific Clippy and an optimized `wasm-pack` smoke build with the wasm32 `RUSTFLAGS` above, including Binaryen validation, then checks the generated JavaScript and WASM magic. Workflow actions are pinned to immutable commit hashes.

The tagged-release workflow is dormant until a `v*` tag is pushed. It rejects a tag that does not equal `v` plus the Cargo package version, whose commit is not on `main`, or whose required signing secrets are absent. Successful tags build six native archives; apply Authenticode and Apple Developer ID signatures; notarize and staple macOS applications; generate SHA-256 checksums and GPG signatures; attach provenance attestations; and create a GitHub Release from the existing tag. Configure the credentials in [release signing](signing.md), then prepare a release by updating `Cargo.toml` and `CHANGELOG.md`, committing those changes, creating an annotated matching tag, and pushing that tag. Crates.io publication remains a separate explicit action.

## Query indexes and local timings

Regenerate the query bundle and the language packs with `cargo run --locked -- reindex --force`. This reads the committed location blob and the existing packs, not EU5 files; a pack of the previous schema is upgraded in place from its own text. Run `cargo test --lib --locked filter::timings:: -- --ignored --nocapture --test-threads=1` for scan-equivalence checks, interleaved timings, output-order crossover tests, and deterministic byte-for-byte bundle regeneration. The previous record predicate is compiled only into unit tests; production queries do not retain a fallback record scan or a growing cache.

Categorical selections use compact sparse postings or dense bitmaps, with OR inside each field and AND between fields. Numeric range boundaries use binary search, followed by materializing the matching IDs. Exact RGB uses the existing bounded color lookup. Search normalizes input once, then verifies exact substrings against the rarest bundled trigram posting or the current candidate mask, whichever has fewer IDs. One/two-byte searches verify the current candidates. Normalization retains alphanumeric characters from every script while folding common Latin diacritics and ignoring punctuation and Unicode whitespace; the separate sort key preserves punctuation and spacing.

Every column has precomputed ascending and descending orders; loading derives the inverse integer ranks from them. Full results copy their existing order. Sparse results sort only matching IDs by rank when `k * (floor(log2(k)) + 1) < n / 2`; dense results scan the existing order with constant-time bitmap membership. This conservative threshold was checked against direct order scanning for cardinalities from 1 through 28,573, including a 1,024-row rank sort. The complete query is not O(1) or O(log n): bitmap operations cost O(n/64), numeric materialization costs O(r), candidate verification depends on query length and candidate count, and emitting k IDs costs at least O(k).

On 2026-12-06, Rust 1.102 nightly, Linux x86-64-v3, and EU5 1.4.8 build `26547371`, the unoptimized development test measured the following medians after 10 warm-ups and 101 alternating indexed/scan samples. Each query's IDs were also compared with the old scan across all 25 columns in both directions. These timings are local diagnostic measurements, not native release or browser results. With the Korean pack installed, the same test measured 0.584 ms for the one-syllable search `스` (3,326 rows, 3.6x over the scan), 0.018 ms for the localized substring `스톡` and 0.017 ms for the English substring `stock`; decoding and validating the pack, which builds its search text and inverse ranks, took 150 ms.

| Query | Rows | Previous scan | Indexed | Speedup |
| --- | ---: | ---: | ---: | ---: |
| All locations | 28,573 | 2.267 ms | 0.007 ms | 333x |
| Default Land | 21,041 | 4.238 ms | 0.472 ms | 9.0x |
| Land, coastal, food-producing | 2,695 | 6.190 ms | 0.362 ms | 17x |
| Harbor 0.5 through 0.75 | 415 | 1.923 ms | 0.096 ms | 20x |
| One-letter search `a` | 22,773 | 2.703 ms | 1.608 ms | 1.7x |
| Substring `stock` | 6 | 2.995 ms | 0.018 ms | 166x |
| First record's province | 7 | 3.512 ms | 0.013 ms | 274x |
| Exact RGB | 1 | 1.441 ms | 0.010 ms | 142x |

The query bundle is 1,315,337 compressed bytes; its bitcode payload is 4,786,442 bytes. Before inverse ranks were derived at load, it was 2,232,182 and 7,643,801 bytes. The location bundle is 718,586 bytes. The ten language packs are between 774,553 and 1,436,314 bytes each, 10.3 MB together (16.7 MB while they stored search text and ranks), and the fonts are 4.2 MB together. Decompression and validation of both bundles plus engine restoration, which now builds the ranks, took 129 ms in this run. Query scratch space is two 447-word bitmaps for 28,573 records, plus the result ID vector. All stored indexes and lookup tables are bounded by the immutable dataset. On 2026-12-06 all 545 default tests passed locally (571 with `--features font-tool`), as did the normally ignored timing, regeneration and imported-blob checks.

## Interface timings

Run `cargo test --release --lib perf -- --ignored --nocapture --test-threads=1` for timings of the interface phases over the committed bundles, and `EU5_SCREENSHOT_DIR=<empty directory> cargo test --lib screens -- --ignored` to render review screenshots of the real application in several locales and sizes. On 2026-11-24, Rust 1.102 nightly, Linux x86-64-v3, optimized profile, a 1440 by 900 window and the default Land result of 21,041 rows, medians and 95th percentiles over 101 samples were:

| Phase | Median | 95th percentile |
| --- | ---: | ---: |
| `update` for a search keystroke, including the filter query | 0.042 ms | 0.351 ms |
| `view`, tree diff and layout of the whole interface | 0.024 ms | 0.026 ms |
| Wheel event on the result grid | 0.003 ms | 0.004 ms |
| Offscreen frame at scale factor 2: draw, render and pixel readback (31 samples) | 3.64 ms | 4.71 ms |

The frame figure includes reading 2880 by 1800 pixels back from the GPU, which a displayed frame does not do. None of these phases depends on the number of result rows beyond the filter query itself, because the grid draws only visible cells.

Browser behaviour was checked in headless Chromium through the WebGL 2 path: the site palette in both modes, Korean and Arabic with their language and font packs fetched on selection, Korean text typed into the search field, the view-state string mirrored into the page address and restored after a reload, and the narrow layout. The WebGPU path could not be checked on hardware in that environment: its software adapter destroys the device within a second even on a bare page that only requests a device and clears a canvas, so the same loss under this application says nothing about hardware adapters. WebGPU needs a pass in a desktop browser before a deployment relies on it. Browser frame intervals were not measured.
