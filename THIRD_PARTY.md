# Sources

This project uses GPL-3.0-only. See [LICENSE](LICENSE).

- [GIF89a Appendix F](https://www.w3.org/Graphics/GIF/spec-gif89a.txt) describes variable
  widths, end and clear markers and least-significant-bit-first packing.
- [TIFF 6.0 section 13](https://trap.mtview.ca.us/~tom/tech/file-formats/TIFF.html)
  describes LZW coding and the earlier width switch.
- [weezl 0.2.1](https://docs.rs/weezl/0.2.1/weezl/) from the image-rs developers
  is available under MIT OR Apache-2.0. This port follows parts of its public API.
  Cargo downloads the pinned crate for comparisons. The test harness generates
  synthetic byte sequences. The reference source and its fixtures are not bundled.
- [Rattle](https://github.com/anthropics/rattle) is a separate build dependency.
