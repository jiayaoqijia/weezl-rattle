---
name: weezl-rattle
description: Encode or decode incremental LZW streams and verify dictionary, width and bit-packing changes in weezl-rattle.
license: GPL-3.0-only
---

# Streaming LZW

Read README.md, SOUNDNESS.md and SECURITY.md. Use the pinned Linux toolchain.
Run `bazel build //...`, the example and `./tests/run.sh`.

Use `weezl::encode::Encoder` and `weezl::decode::Decoder` from the Rust adapter.
Choose the bit order and growth convention separately. Use a minimum size of
2–8 and validate input values against the selected alphabet. Supply raw bytes
without the enclosing container. For incremental calls advance by consumed_in,
retain exactly consumed_out bytes and drain to Done. Call finish before the
last encoder chunk. Use reset before retrying a failed vector operation.
Limit total output and require the end marker.

Check lzw_code for the decoder's next code and one-entry encoder lead, lzw_dict
for phrase links, lzw_encode and lzw_decode for table mutation, and lzw_bits
for the low-bit register. Preserve independence between the record proofs and
the test oracle. When a compressed stream differs, check the complete-word
reference, upstream readback and documented promotion case before changing
any policy. Never count a legal byte difference as an exact byte match.
