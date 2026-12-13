# Licensing

Beta Examination is free software, dual-licensed under either of

* MIT license ([LICENSE-MIT](LICENSE-MIT)), or
* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)),

at your option.

## Third-party components

* **Slint** (GUI toolkit, <https://slint.dev>) is used under the *Slint Royalty-free Desktop,
  Mobile, and Web Applications License v2.0*, which allows its use in desktop applications
  free of charge, provided the application carries an attribution. The attribution is the
  `AboutSlint` badge in the application's *Settings* tab. Anyone who redistributes a
  modified build must keep that badge, or switch to one of Slint's other licences (GPLv3 or
  commercial).
* `option-ext` (pulled in by `dirs`) is MPL-2.0. That is file-level copyleft: it is used
  unmodified, and its source is available on crates.io.
* **Fonts embedded in PDF exports** (`crates/beta-io/fonts/`): Liberation Sans 2.1.5
  (SIL Open Font License 1.1, `LICENSE-OFL.txt`) and DejaVu Sans 2.37 (Bitstream Vera
  licence with public-domain changes, `LICENSE-DejaVu.txt`). Both allow embedding and
  redistribution; the licence files must stay with the fonts.
* All other Rust dependencies are under permissive licences (MIT and/or Apache-2.0, plus a
  few BSD/Zlib/ISC/BSL/Unicode-style ones). Checked with `cargo metadata` on 2026-12-13.
  `cargo about` or `cargo license` produce a full list.
