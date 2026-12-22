// SPDX-License-Identifier: GPL-3.0-only
use weezl::{decode::Decoder, encode::Encoder, BitOrder, BufferResult, LzwError, LzwStatus};

fn take<'a>(xs: &mut &'a [u8], n: usize) -> &'a [u8] {
    let (result, tail) = xs.split_at(n);
    *xs = tail;
    result
}
fn blob<'a>(xs: &mut &'a [u8]) -> &'a [u8] {
    let n = u32::from_le_bytes(take(xs, 4).try_into().unwrap());
    take(xs, n as usize)
}

fn chunked(
    data: &[u8],
    split: usize,
    stride: usize,
    capacity: usize,
    mut run: impl FnMut(&[u8], &mut [u8], bool) -> BufferResult,
) -> Vec<u8> {
    let mut pos = 0;
    let mut end = split;
    let mut output = Vec::new();
    let mut buf = vec![0; capacity + 1];
    let mut final_chunk = false;
    loop {
        buf.fill(0xee);
        let r = run(&data[pos..end], &mut buf[..capacity], final_chunk);
        assert!(r.consumed_in <= end - pos && r.consumed_out <= capacity);
        assert!(buf[r.consumed_out..].iter().all(|&x| x == 0xee));
        pos += r.consumed_in;
        output.extend(&buf[..r.consumed_out]);
        match r.status.unwrap() {
            LzwStatus::Done => {
                assert_eq!(pos, data.len());
                return output;
            }
            LzwStatus::Ok => assert!(r.consumed_in + r.consumed_out > 0),
            LzwStatus::NoProgress => {
                assert_eq!(r.consumed_in + r.consumed_out, 0);
                assert_eq!(pos, end);
                assert!(!final_chunk, "stalled with final input");
                end = (end + stride).min(data.len());
                final_chunk = end == data.len();
            }
        }
    }
}

fn compare(mut fixture: &[u8], path: &str) -> usize {
    let mut emitted = Vec::new();
    let mut differences = 0;
    let (mut pairs, mut raw, mut invalid, mut splits) = (0, 0, 0, 0);
    while !fixture.is_empty() {
        let header = take(&mut fixture, 4);
        let size = header[1];
        let order = if header[2] == 1 {
            BitOrder::Msb
        } else {
            BitOrder::Lsb
        };
        let tiff = header[3] == 1;
        let mut enc = if tiff {
            Encoder::with_tiff_size_switch(order, size)
        } else {
            Encoder::new(order, size)
        }
        .unwrap();
        let mut dec = if tiff {
            Decoder::with_tiff_size_switch(order, size)
        } else {
            Decoder::new(order, size)
        }
        .unwrap();
        let source = blob(&mut fixture);
        let bytes = blob(&mut fixture);
        if header[0] == 3 {
            assert_eq!(dec.decode(bytes), Err(LzwError::InvalidCode));
            assert_eq!(dec.decode(bytes), Err(LzwError::InvalidCode));
            invalid += 1;
            continue;
        }
        assert!(
            dec.decode(bytes).as_deref() == Ok(source),
            "decode {:?} source length {}",
            header,
            source.len()
        );
        assert!(dec.has_ended());
        let mut tail = bytes.to_vec();
        tail.extend([0xee, 0xdd]);
        let mut dst = vec![0; source.len() + 1];
        dec.reset();
        let r = dec.decode_bytes(&tail, &mut dst);
        assert_eq!(r.status, Ok(LzwStatus::Done));
        assert_eq!(r.consumed_in, bytes.len());
        assert_eq!(&dst[..r.consumed_out], source);
        assert_eq!(dec.decode_bytes(&[1], &mut dst).consumed_in, 0);
        dec.reset();
        let small = chunked(bytes, 0, 1, 1, |i, o, _| dec.decode_bytes(i, o));
        assert!(small == source);
        splits += 1;
        if header[0] == 2 {
            raw += 1;
            continue;
        }
        assert_eq!(header[0], 1);
        let greedy = blob(&mut fixture);
        let wire = enc.encode(source).unwrap();
        assert!(wire == greedy, "greedy {header:?} length {}", source.len());
        if wire != bytes {
            differences += 1;
        }
        emitted.extend(&header[1..]);
        for field in [source, wire.as_slice()] {
            emitted.extend((field.len() as u32).to_le_bytes());
            emitted.extend(field);
        }
        enc.reset();
        let small = chunked(source, 0, 1, 1, |i, o, final_chunk| {
            if final_chunk {
                enc.finish();
            }
            enc.encode_bytes(i, o)
        });
        assert!(small == greedy);
        splits += 1;
        if source.len() <= 64 {
            for i in 0..=source.len() {
                enc.reset();
                let coded = chunked(source, i, 128, 3, |i, o, last| {
                    if last {
                        enc.finish();
                    }
                    enc.encode_bytes(i, o)
                });
                assert!(coded == greedy);
                splits += 1;
            }
            for i in 0..=bytes.len() {
                dec.reset();
                assert!(chunked(bytes, i, 128, 3, |i, o, _| dec.decode_bytes(i, o)) == source);
                splits += 1;
            }
        }
        pairs += 1;
    }
    assert_eq!((pairs, raw, invalid), (984, 196, 56));
    println!("Compared {pairs} encoder streams, {raw} control streams, {invalid} invalid streams");
    println!("{splits} incremental replays");
    assert_eq!(differences, 24);
    println!(
        "{} equal byte streams, {differences} dictionary promotion differences",
        pairs - differences
    );
    std::fs::write(path, emitted).unwrap();
    pairs + raw + invalid
}

fn checks() {
    for size in [0, 1, 9, 12, 13, 255] {
        assert!(Encoder::new(BitOrder::Lsb, size).is_err());
        assert!(Decoder::new(BitOrder::Msb, size).is_err());
    }
    let mut enc = Encoder::new(BitOrder::Lsb, 2).unwrap();
    let mut dec = Decoder::new(BitOrder::Lsb, 2).unwrap();
    assert_eq!(
        enc.encode_bytes(&[1, 2], &mut []).status,
        Ok(LzwStatus::NoProgress)
    );
    assert_eq!(
        dec.decode_bytes(&[1, 2], &mut []).status,
        Ok(LzwStatus::NoProgress)
    );
    assert_eq!(enc.encode(&[4]), Err(LzwError::InvalidCode));
    enc.reset();
    let mut scratch = [0; 16];
    let r = enc.encode_bytes(&[3, 3, 2], &mut scratch);
    assert_eq!(r.consumed_in, 3);
    enc.reset();
    assert_eq!(enc.encode(&[]).unwrap(), [0x2c]);
    assert_eq!(
        enc.encode_bytes(&[1], &mut scratch).status,
        Ok(LzwStatus::Done)
    );
    enc.reset();
    let source = [3; 10000];
    let wire = enc.encode(&source).unwrap();
    enc.reset();
    assert_eq!(
        enc.encode_bounded(&source, wire.len() - 1),
        Err(LzwError::OutputLimit)
    );
    assert_eq!(dec.decode_bounded(&wire, 9999), Err(LzwError::OutputLimit));
    dec.reset();
    assert_eq!(dec.decode_bounded(&wire, 10000).unwrap(), source);
    for n in 0..wire.len() {
        dec.reset();
        assert_eq!(dec.decode(&wire[..n]), Err(LzwError::MissingEndCode));
    }
    let mut malformed = vec![(6, 0)];
    assert!(lzw_dict::expand(&malformed, 4, 6).is_none());
    assert!(lzw_decode::step(&mut malformed, 4, 0, 6).is_none());
    assert_eq!(malformed, [(6, 0)]);
    assert!(lzw_encode::step(&mut malformed, 4, 0, 4).is_none());
    assert_eq!(malformed, [(6, 0)]);
    let mut full = vec![(0u16, 0u8); 4096 - 258];
    let frozen = full.clone();
    assert!(lzw_decode::step(&mut full, 256, 0, 1).is_some());
    assert_eq!(full, frozen);
    assert_eq!(
        lzw_encode::step(&mut full, 256, 5, 1),
        Some((1, true, true))
    );
    assert!(full.is_empty());
    let mut n = 0;
    for msb in [true, false] {
        for width in 1..=12 {
            for code in 0..(1u16 << width) {
                for count in 0..8 {
                    let prefix = (1u64 << count) - 1;
                    let bits = lzw_bits::append(prefix, count, code, width, msb).unwrap();
                    let pending = if count > 0 {
                        let (p, tail) = lzw_bits::pop(bits, width + count, count, msb).unwrap();
                        assert_eq!(p, prefix);
                        tail
                    } else {
                        bits
                    };
                    assert_eq!(
                        lzw_bits::pop(pending, width, width, msb),
                        Some((code as u64, 0))
                    );
                    n += 1;
                }
            }
        }
    }
    println!("{n} register replays and local error, limit and reset checks");
}

fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    checks();
    let count = compare(&data, &std::env::args().nth(2).unwrap());
    println!("{count} passed");
}
