# Security

Use this unaudited research preview with controlled data. An LZW stream can produce
much more output than its input. Cap compressed bytes, expanded bytes, CPU time
and process memory independently. The dictionary limit bounds a single phrase.
It does not bound a stream's total expansion. A single code can produce thousands
of bytes. Phrase searches scan up to one dictionary per input symbol. A stream of
clear codes can consume time without emitting data.

For untrusted sizes prefer the caller-owned output slice and track a running limit.
For the vector methods pass an explicit cap with encode_bounded or decode_bounded.
The default output cap is 32 MiB. Additional staging and allocation memory are
needed. The limit applies to output collected by one call. Reset before retrying
after an error. A caller using the byte APIs can receive partial output before an
error or missing end marker. Validate completion before committing results.
Check the decoded size against the enclosing format. This library performs no
container parsing, checksums or authentication.

Use private vulnerability reporting for this repository if available. Otherwise
contact the maintainer privately. Include a small, synthetic reproducer, revisions,
bit order, size, growth convention and buffer lengths. Omit sensitive data and
large compressed inputs from public reports.
