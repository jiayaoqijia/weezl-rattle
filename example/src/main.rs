// SPDX-License-Identifier: GPL-3.0-only
//! Round-trip a stream through one-byte destination buffers.
use weezl::{decode::Decoder, encode::Encoder, BitOrder, LzwStatus};

fn main() {
    let data = b"ABABABA";
    let mut encoder = Encoder::new(BitOrder::Lsb, 8).unwrap();
    let wire = encoder.encode(data).unwrap();

    let mut decoder = Decoder::new(BitOrder::Lsb, 8).unwrap();
    let mut pending = wire.as_slice();
    let mut bytes = Vec::new();
    loop {
        let mut dst = [0u8; 1];
        let r = decoder.decode_bytes(pending, &mut dst);
        pending = &pending[r.consumed_in..];
        bytes.extend_from_slice(&dst[..r.consumed_out]);
        match r.status.unwrap() {
            LzwStatus::Done => break,
            LzwStatus::Ok => (),
            LzwStatus::NoProgress => panic!("input exhausted before the end marker"),
        }
    }
    assert_eq!(bytes, data);
    assert!(pending.is_empty());
    println!(
        "Decoded ABABABA from {} compressed bytes with one-byte output",
        wire.len()
    );
}
