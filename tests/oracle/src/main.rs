// SPDX-License-Identifier: GPL-3.0-only
//! Generate inert source and compressed byte pairs with the locked Rust crate.
use weezl::{decode::Decoder, encode::Encoder, BitOrder, LzwStatus};

fn blob(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
}
fn order(msb: bool) -> BitOrder {
    if msb {
        BitOrder::Msb
    } else {
        BitOrder::Lsb
    }
}
fn decoder(msb: bool, tiff: bool, size: u8) -> Decoder {
    if tiff {
        Decoder::with_tiff_size_switch(order(msb), size)
    } else {
        Decoder::new(order(msb), size)
    }
}

fn pair(out: &mut Vec<u8>, size: u8, msb: bool, tiff: bool, data: &[u8]) {
    let mut encoder = if tiff {
        Encoder::with_tiff_size_switch(order(msb), size)
    } else {
        Encoder::new(order(msb), size)
    };
    let wire = encoder.encode(data).unwrap();
    crossread(msb, tiff, size, &wire, data);
    let greedy = reference(msb, tiff, size, data, false);
    if greedy != wire {
        assert_eq!(
            reference(msb, tiff, size, data, true),
            wire,
            "unexpected encoder difference"
        );
    }
    if size == 5 && data.len() == 36 {
        assert_ne!(wire, greedy);
        if !msb && !tiff {
            println!(
                "size 5 promotion boundary, greedy reference {} bytes versus upstream {}",
                greedy.len(),
                wire.len()
            );
        }
    }
    out.extend([1, size, msb as u8, tiff as u8]);
    blob(out, data);
    blob(out, &wire);
    blob(out, &greedy);
}

fn crossread(msb: bool, tiff: bool, size: u8, wire: &[u8], data: &[u8]) {
    let mut turns = 0;
    let mut back = vec![0; data.len() + 1];
    let mut reader = decoder(msb, tiff, size);
    let mut pos = 0;
    let mut n = 0;
    loop {
        turns += 1;
        assert!(turns <= wire.len() * 3 + 4);
        let r = reader.decode_bytes(&wire[pos..], &mut back[n..]);
        pos += r.consumed_in;
        n += r.consumed_out;
        match r.status.unwrap() {
            LzwStatus::Done => break,
            LzwStatus::Ok => (),
            _ => panic!("incomplete upstream stream"),
        }
    }
    assert_eq!(&back[..n], data);
}

// A separate complete-word map and one-bit-at-a-time packer, independent
// of the port's prefix chains. The alternate policy models weezl 0.2.1
// when a node transitions from 16 sparse edges to a dense index.
fn reference(msb: bool, tiff: bool, size: u8, data: &[u8], promotion: bool) -> Vec<u8> {
    let clear = 1u16 << size;
    let mut next = clear + 2;
    let mut map = std::collections::BTreeMap::<Vec<u8>, u16>::new();
    let mut degree = [0u16; 4096];
    let mut codes = vec![clear];
    if let Some((&b, rest)) = data.split_first() {
        let mut pending = vec![b];
        let mut code = b as u16;
        for &byte in rest {
            pending.push(byte);
            if let Some(&k) = map.get(&pending) {
                code = k;
                continue;
            }
            codes.push(code);
            if next == 4096 {
                codes.push(clear);
                map.clear();
                degree.fill(0);
                next = clear + 2;
            } else {
                if !promotion || degree[code as usize] != 16 {
                    map.insert(pending, next);
                }
                degree[code as usize] += 1;
                next += 1;
            }
            pending = vec![byte];
            code = byte as u16;
        }
        codes.push(code);
    }
    codes.push(clear + 1);
    pack(msb, tiff, size, &codes)
}

fn pack(msb: bool, tiff: bool, size: u8, codes: &[u16]) -> Vec<u8> {
    // Literal and control streams with an independent monotone code schedule.
    let clear = 1u16 << size;
    let mut stream = vec![];
    let mut used = 0usize;
    let mut width = size + 1;
    let mut first = true;
    let mut next = clear + 2;
    for &code in codes {
        for bit in 0..width {
            if used % 8 == 0 {
                stream.push(0);
            }
            let shift = if msb { width - 1 - bit } else { bit };
            let dest = if msb { 7 - used % 8 } else { used % 8 };
            stream[used / 8] |= (((code >> shift) & 1) as u8) << dest;
            used += 1;
        }
        if code == clear {
            first = true;
            width = size + 1;
            next = clear + 2;
        } else if first {
            first = false;
        } else if next < 4096 {
            next += 1;
            if width < 12 && next + (tiff as u16) == 1 << width {
                width += 1;
            }
        }
    }
    stream
}

fn raw(out: &mut Vec<u8>, msb: bool, tiff: bool, size: u8, codes: &[u16]) {
    let stream = pack(msb, tiff, size, codes);
    let mut d = decoder(msb, tiff, size);
    let mut back = vec![0; codes.len() * 4 + 64];
    let mut n = 0;
    let mut at = 0;
    // Repeated clear markers can advance only the upstream internal bit
    // buffer. A successful call need not consume an external byte.
    let mut turns = 0;
    let valid = loop {
        turns += 1;
        assert!(turns <= codes.len() + 4);
        let r = d.decode_bytes(&stream[at..], &mut back[n..]);
        n += r.consumed_out;
        at += r.consumed_in;
        match r.status {
            Ok(LzwStatus::Done) => break true,
            Err(_) => break false,
            Ok(LzwStatus::Ok) if n<back.len() => (),
            _ => panic!("incomplete source codes {msb} {size} {tiff} {} consumed {at} of {} output {n} first {:?} {r:?}",codes.len(),stream.len(),&codes[..codes.len().min(10)]),
        }
    };
    out.extend([if valid { 2 } else { 3 }, size, msb as u8, tiff as u8]);
    blob(out, &back[..n]);
    blob(out, &stream);
}

fn readback(mut xs: &[u8]) {
    fn take<'a>(xs: &mut &'a [u8], n: usize) -> &'a [u8] {
        let (a, b) = xs.split_at(n);
        *xs = b;
        a
    }
    fn field<'a>(xs: &mut &'a [u8]) -> &'a [u8] {
        let n = u32::from_le_bytes(take(xs, 4).try_into().unwrap()) as usize;
        take(xs, n)
    }
    let mut count = 0;
    while !xs.is_empty() {
        let h = take(&mut xs, 3);
        let data = field(&mut xs);
        let wire = field(&mut xs);
        crossread(h[1] != 0, h[2] != 0, h[0], wire, data);
        count += 1;
    }
    assert_eq!(count, 984);
    println!("Rust verified {count} emitted streams");
}

fn main() {
    if std::env::args().nth(1).unwrap() == "--readback" {
        return readback(&std::fs::read(std::env::args().nth(2).unwrap()).unwrap());
    }
    let mut out = Vec::new();
    for size in 2..=8 {
        for msb in [false, true] {
            for tiff in [false, true] {
                let clear = 1u16 << size;
                let max = (clear - 1) as u8;
                let mut random = vec![];
                let mut state = 0x6740ba5du32;
                for _ in 0..30000 {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    random.push((state >> 24) as u8 & max);
                }
                for n in [
                    0, 1, 2, 3, 4, 6, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 254, 255, 256, 257,
                    512, 1024,
                ] {
                    pair(&mut out, size, msb, tiff, &random[..n]);
                }
                for n in [3, 4, 35, 512, 4097, 65535] {
                    pair(&mut out, size, msb, tiff, &vec![max; n]);
                }
                for n in [7, 31, 777] {
                    pair(&mut out, size, msb, tiff, &[1, 0, 1, 1, 2, 3].repeat(n));
                }
                pair(&mut out, size, msb, tiff, &random);
                // For unique adjacent pairs, the end marker alone switches
                // width when the final literal completes the threshold.
                let threshold = clear - 1 - (tiff as u16);
                for n in threshold - 1..=threshold + 1 {
                    let source = (0..n).map(|b| b as u8).collect::<Vec<_>>();
                    pair(&mut out, size, msb, tiff, &source);
                }
                if size == 5 {
                    let mut sample = vec![];
                    for n in 1..=17 {
                        sample.extend([0, n]);
                    }
                    sample.extend([0, 17]);
                    pair(&mut out, size, msb, tiff, &sample);
                }
                let e = clear + 1;
                for codes in [
                    vec![e],
                    vec![clear, e],
                    vec![0, e],
                    vec![clear, clear, 2, e],
                    vec![clear, 2, clear, 1, e],
                    vec![clear, 0, clear + 2, e],
                    vec![clear, clear + 2, e],
                    vec![clear, 1, clear + 3, e],
                ] {
                    raw(&mut out, msb, tiff, size, &codes);
                }
                let mut deferred = vec![clear];
                deferred.extend((0..5000).map(|i| i % clear));
                deferred.extend([4095, clear, 1, e]);
                raw(&mut out, msb, tiff, size, &deferred);
            }
        }
    }
    std::fs::write(std::env::args().nth(1).unwrap(), out).unwrap();
}
