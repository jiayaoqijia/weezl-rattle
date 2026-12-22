# Verification boundary

Run the [quickstart](README.md) with the pinned Linux compiler. A successful
`bazel build //...` checks the total Rattle library contracts. The AnTT models
specify functional results, including the new dictionary after mutable calls.

## Phrase state

With minimum size s, the alphabet consists of the integers below 2^s. The next
two codes mean clear and end. A table containing n links represents codes from
2^s + 2 through 2^s + 1 + n. Each link names an earlier prefix and a suffix byte.

The [encoder step](lzw_encode/specs/Lib.antt) searches for the oldest matching
link. A hit extends the pending phrase. On a miss the step requests emission
of the old phrase and makes the byte the new pending phrase. It inserts a
link if there is space and otherwise requests a clear.

The [decoder step](lzw_decode/specs/Lib.antt) builds a stack by visiting the
prefix chain backwards. Its last element supplies the leading byte. On a
next-code reference, the preceding phrase supplies the stack and the caller
emits the leading byte once more. With no previous phrase the forward
reference is invalid. The decoder freezes a full table until a clear code.
The exact postcondition includes returned data and table, and an error leaves
the table unchanged.

## Timing and bits

The decoder's next available code determines its width, capped at twelve.
TIFF uses the next available code plus one for this decision. The encoder
normally has one additional link. At finish, it emits its pending phrase
with that lead and the end marker without it. These can differ in width.
For size 2, three distinct symbols under GIF timing can require three bits
for the last symbol and four for the end marker.

The [register model](lzw_bits/specs/Lib.antt) describes appending, splitting and
padding with powers of two. The representation uses the low count bits of a
number. In MSB order, extract the high part of those bits first. In LSB order,
extract the low part first. The conditions on register size reject stale high
bits and over-wide codes.

## Trust and limits

The contracts relate the individual functions to these definitions. They do
not establish the validity of every possible table supplied by an external
caller, a global invariant of the Rust adapter, compressor and decompressor
inversion, uniqueness of compressed bytes or universal interoperability.
The adapter manages flags, input consumption, pending output and vector
limits. Those behaviors are tested only. The specifications, compiler, AnTT,
platform and standard library remain trusted. See [SECURITY.md](SECURITY.md).

## Mutation checks

Each [control](evidence/controls.tsv) changes one expression in a Rattle source file.
To reproduce a check, replace the original text with the substitution, build the
affected library with Bazel and inspect the open goals. Restore that expression
before the next control. The substitution of zero for a linked suffix left the
expansion loop invariant open over the new accumulator. Each of the other fourteen
changes left at least one return postcondition open.
