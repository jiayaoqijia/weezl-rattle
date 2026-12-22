# weezl-rattle

<img src="docs/logo.svg" width="88" alt="A repeated phrase becomes two codes">

Encode or decode raw LZW bytes as they arrive. The port supports GIF and TIFF code
growth, both bit orders, minimum code sizes 2 through 8 and dictionaries up to 12 bits.
The compatibility reference is [weezl 0.2.1](https://docs.rs/weezl/0.2.1/weezl/).

**Research preview.** Rattle verifies the dictionary, phrase transitions, code widths
and packing primitives. Rust coordinates the input and output buffers. That adapter
has differential tests only. The port omits image containers, predictors, asynchronous
I/O and full API parity. Compressed bytes can differ from the reference. Use controlled
inputs and independent resource limits. This code has no production audit.

## Quickstart

Use x86-64 Linux with Bazel 9.4.0, Rust and Cargo. Clone
[Rattle at 3237c1496](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56)
into a sibling directory named `rattle`. [MODULE.bazel](MODULE.bazel) expects its
module at `../rattle/rattle`. From this repository's root run the following commands.
Cargo downloads the locked comparison dependency on the first run.

```bash
bazel build //...
bazel-bin/example/example
./tests/run.sh
```

## Incremental use

The [example](example/src/main.rs) recovers `ABABABA` through a one-byte destination.
A Rust target in this Bazel workspace can depend on `//weezl`.

| Convention | Encoder | Decoder |
| --- | --- | --- |
| GIF, 4-bit indices | `Encoder::new(BitOrder::Lsb, 4)?` | `Decoder::new(BitOrder::Lsb, 4)?` |
| TIFF, 8-bit symbols | `Encoder::with_tiff_size_switch(BitOrder::Msb, 8)?` | `Decoder::with_tiff_size_switch(BitOrder::Msb, 8)?` |

Remove GIF sub-block lengths before decoding. Provide the exact bit order and
minimum size. A source byte must be below the clear code, which equals two raised to
the minimum size. Constructors return an error for sizes outside 2–8. A TIFF-style
width switch can be used independently of the bit order.

1. Give `encode_bytes` or `decode_bytes` the current input slice and a writable
   destination. Advance the input by `consumed_in` and keep exactly `consumed_out`
   bytes. The counts remain meaningful on an error.
2. On the final encoder input slice call `finish()` before submitting that slice.
   You can also call it with no input left. Resubmit any unconsumed suffix until
   `Done`. A repeated call to `finish()` has no extra effect.
3. Give the decoder more input on `NoProgress` when there is space to write. A
   stream ending without the end marker is incomplete. An empty destination
   causes no progress. Pending output can span several calls without new input.
4. Both codecs stay at `Done` until `reset()`. The decoder leaves bytes beyond
   the byte containing the end marker unconsumed. Bits remaining in that last byte
   are ignored. A decoder error requires a reset.

For whole buffers use `encode` or `decode`. Each defaults to 32 MiB of output.
`encode_bounded` and `decode_bounded` take an explicit output limit. A failed
convenience call may advance the codec and discard partial output, including on
`OutputLimit`. Reset before retrying. Convenience decoding returns only the bytes
before the first end marker. Use `decode_bytes` when trailing data matters.

## What is proved

```mermaid
flowchart LR
    A[Source byte] --> B[Prefix lookup]
    B --> C[Encoder transition]
    C --> D[Pack codes]
    D --> E[Compressed bytes]
    E --> F[Unpack codes]
    F --> G[Decoder transition]
    G --> H[Phrase stack]
    H --> I[Output bytes]
    W[Width schedule] --> D
    W --> F
```

| Total Rattle target | Functional contract |
| --- | --- |
| [lzw_bits](lzw_bits/specs/Lib.antt) | Append or remove a symbol in the specified order, or pad a partial byte. Reject malformed register states. |
| [lzw_code](lzw_code/specs/Lib.antt) | Clear code, code widths, control cases and the one legal forward reference. |
| [lzw_dict](lzw_dict/specs/Lib.antt) | First matching prefix and suffix, bounded expansion through strictly earlier links. |
| [lzw_encode](lzw_encode/specs/Lib.antt) | One input byte changes the table and pending phrase and determines whether to emit a code and clear. |
| [lzw_decode](lzw_decode/specs/Lib.antt) | One code changes the table and returns a reversed phrase with an optional repeated byte. Failed transitions preserve the table. |

The [Rust adapter](weezl/src) handles queue draining, reset, finishing and limits.
There is no proof of an entire round trip, streaming equivalence, performance or
correspondence with Rust. See [SOUNDNESS.md](SOUNDNESS.md) and
[SECURITY.md](SECURITY.md).

## Interoperability

The encoder emits an initial clear. It uses the longest matching phrase and clears
on the first missing dictionary edge when all 4,096 slots are occupied. The decoder
accepts an omitted initial clear, consecutive clears and deferred clearing. It
freezes additions to a full dictionary. Buffer consumption can differ from weezl
because this reader pulls only enough bytes to obtain the current code.

A reproducible difference occurs with minimum size 5. Concatenate the pairs
`[0, 1]` through `[0, 17]`, then append `[0, 17]` again. In GIF-style LSB order
the greedy stream has 29 bytes and the pinned reference emits 30. The reference's
transition from 16 sparse continuations to a dense table can lead to a different
choice of phrase. Compare decompressed data for interoperability. Preserve the
original bytes separately if exact compressed representation matters.

## Linux comparison

The [test oracle](tests/oracle/src/main.rs) generates 1,236 cases in both bit orders,
with both width conventions and all seven supported alphabet sizes.

- All 984 source streams matched an independent complete-word encoder with a
  bit-at-a-time packer. The pinned weezl decoder recovered the original bytes
  from every emitted stream. The port also decoded the streams emitted by weezl.
- Comparison with the pinned encoder gave 960 identical streams and 24 byte
  differences. The oracle checked each difference against a second dictionary
  policy for the 16-edge transition.
- Another 196 streams exercise clear, end, omitted initial clear, the next-code
  case and deferred dictionary clearing. Both decoders rejected 56 invalid streams.

The [adapter tests](tests/weezl_test/src/main.rs) also run 22,610 incremental replays
and 131,040 register checks. These reuse inputs and are separate from the 1,236 cases.
They include one-byte destinations, every cut of small streams, exact output limits,
truncated input and a reset with a current word pending.

Fifteen distinct [source substitutions](evidence/controls.tsv) left proof goals open.
Eight came from independent review. They include a missed clear, an incorrect leading
byte and a late TIFF width change. Both restored builds passed.
