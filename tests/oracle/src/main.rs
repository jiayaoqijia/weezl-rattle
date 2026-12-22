// SPDX-License-Identifier: GPL-3.0-only
//! Generate inert source and compressed byte pairs with the locked Rust crate.
use weezl::{BitOrder,encode::Encoder,decode::Decoder,LzwStatus};

fn blob(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
}
fn order(msb: bool) -> BitOrder { if msb { BitOrder::Msb } else { BitOrder::Lsb } }
fn decoder(msb: bool,tiff: bool,size: u8) -> Decoder {
    if tiff { Decoder::with_tiff_size_switch(order(msb),size) } else { Decoder::new(order(msb),size) }
}

fn pair(out: &mut Vec<u8>,size: u8,msb: bool,tiff: bool,data: &[u8]) {
    let mut encoder = if tiff { Encoder::with_tiff_size_switch(order(msb),size) }
        else { Encoder::new(order(msb),size) };
    let wire = encoder.encode(data).unwrap();
    let mut back = vec![0;data.len()+1];
    let mut reader = decoder(msb,tiff,size);
    let mut pos = 0;
    let mut n = 0;
    loop {
        let r = reader.decode_bytes(&wire[pos..],&mut back[n..]);
        pos+=r.consumed_in;
        n+=r.consumed_out;
        match r.status.unwrap() {
            LzwStatus::Done => break,
            LzwStatus::Ok if r.consumed_in+r.consumed_out>0 => (),
            _ => panic!("incomplete upstream stream"),
        }
    }
    assert_eq!(&back[..n],data);
    out.extend([1,size,msb as u8,tiff as u8]);
    blob(out,data);blob(out,&wire);
}

fn raw(out: &mut Vec<u8>,msb: bool,tiff: bool,size: u8,codes: &[u16]) {
    // Literal and control streams with an independent monotone code schedule.
    let clear = 1u16 << size;
    let mut stream = vec![];
    let mut used = 0usize;
    let mut width = size+1;
    let mut first = true;
    let mut next = clear+2;
    for &code in codes {
        for bit in 0..width {
            if used%8==0 { stream.push(0); }
            let shift = if msb { width-1-bit } else { bit };
            let dest = if msb { 7-used%8 } else { used%8 };
            stream[used/8] |= (((code>>shift)&1) as u8) << dest;
            used+=1;
        }
        if code == clear {
            first = true; width=size+1; next=clear+2;
        } else if first {
            first=false;
        } else if next<4096 {
            next+=1;
            if width<12 && next+(tiff as u16)==1<<width { width+=1; }
        }
    }
    let mut d = decoder(msb,tiff,size);
    let mut back = vec![0;codes.len()*4+64];
    let mut n = 0;
    let mut at = 0;
    // Repeated clear markers can advance only the upstream internal bit
    // buffer. A successful call need not consume an external byte.
    let mut turns = 0;
    let valid = loop {
        turns += 1;
        assert!(turns <= codes.len() + 4);
        let r = d.decode_bytes(&stream[at..],&mut back[n..]);
        n+=r.consumed_out;
        at+=r.consumed_in;
        match r.status {
            Ok(LzwStatus::Done) => break true,
            Err(_) => break false,
            Ok(LzwStatus::Ok) if n<back.len() => (),
            _ => panic!("incomplete source codes {msb} {size} {tiff} {} consumed {at} of {} output {n} first {:?} {r:?}",codes.len(),stream.len(),&codes[..codes.len().min(10)]),
        }
    };
    out.extend([if valid {2} else {3},size,msb as u8,tiff as u8]);
    blob(out,&back[..n]);blob(out,&stream);
}

fn main() {
    let mut out = Vec::new();
    for size in 2..=8 {
        for msb in [false,true] {
            for tiff in [false,true] {
                let clear = 1u16 << size;
                let max = (clear-1) as u8;
                let mut random = vec![];
                let mut state = 0x6740ba5du32;
                for _ in 0..30000 {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    random.push((state >> 24) as u8 & max);
                }
                for n in [0,1,2,3,4,6,7,8,15,16,31,32,63,64,127,128,254,255,256,257,512,1024] {
                    pair(&mut out,size,msb,tiff,&random[..n]);
                }
                for n in [3,4,35,512,4097,65535] {
                    pair(&mut out,size,msb,tiff,&vec![max;n]);
                }
                for n in [7,31,777] {
                    pair(&mut out,size,msb,tiff,&[1,0,1,1,2,3].repeat(n));
                }
                pair(&mut out,size,msb,tiff,&random);
                let e = clear+1;
                for codes in [vec![e],vec![clear,e],vec![0,e],vec![clear,clear,2,e],
                              vec![clear,2,clear,1,e],vec![clear,0,clear+2,e],
                              vec![clear,clear+2,e],vec![clear,1,clear+3,e]] {
                    raw(&mut out,msb,tiff,size,&codes);
                }
                let mut deferred = vec![clear];
                deferred.extend((0..5000).map(|i|i%clear));
                deferred.extend([4095,clear,1,e]);
                raw(&mut out,msb,tiff,size,&deferred);
            }
        }
    }
    std::fs::write(std::env::args().nth(1).unwrap(),out).unwrap();
}
