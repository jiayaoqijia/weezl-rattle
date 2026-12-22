// SPDX-License-Identifier: GPL-3.0-only
//! Incremental GIF/TIFF LZW. Dictionary updates, phrase expansion, symbol widths
//! and the elementary bit-register operations are in total Rattle libraries.
//! The orchestration and convenience APIs here are tested Rust.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitOrder {
    Msb,
    Lsb,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LzwStatus {
    Ok,
    NoProgress,
    Done,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LzwError {
    InvalidCode,
    InvalidSize,
    MissingEndCode,
    OutputLimit,
}
#[must_use]
#[derive(Clone, Copy, Debug)]
pub struct BufferResult {
    pub consumed_in: usize,
    pub consumed_out: usize,
    pub status: Result<LzwStatus, LzwError>,
}

const LIMIT: usize = 32 * 1024 * 1024;

fn progress(i: usize, n: usize, state: Result<bool, LzwError>) -> BufferResult {
    let status = state.map(|done| {
        if done {
            LzwStatus::Done
        } else if i == 0 && n == 0 {
            LzwStatus::NoProgress
        } else {
            LzwStatus::Ok
        }
    });
    BufferResult {
        consumed_in: i,
        consumed_out: n,
        status,
    }
}

#[derive(Clone, Copy)]
struct Config {
    size: u8,
    clear: u16,
    msb: bool,
    tiff: bool,
}
impl Config {
    fn new(order: BitOrder, size: u8, tiff: bool) -> Result<Self, LzwError> {
        let clear = lzw_code::clear(size);
        if clear == 0 {
            return Err(LzwError::InvalidSize);
        }
        Ok(Self {
            size,
            clear,
            msb: order == BitOrder::Msb,
            tiff,
        })
    }
    fn width(self, used: usize, ahead: bool) -> Result<u8, LzwError> {
        lzw_code::width(self.size, used, self.tiff, ahead).ok_or(LzwError::InvalidCode)
    }
}

#[derive(Default)]
struct Register {
    bits: u64,
    count: u8,
}
impl Register {
    fn push(&mut self, c: Config, code: u16, width: u8) -> Result<(), LzwError> {
        self.bits = lzw_bits::append(self.bits, self.count, code, width, c.msb)
            .ok_or(LzwError::InvalidCode)?;
        self.count += width;
        Ok(())
    }
    fn pop(&mut self, c: Config, width: u8) -> Result<u16, LzwError> {
        let (code, rest) =
            lzw_bits::pop(self.bits, self.count, width, c.msb).ok_or(LzwError::InvalidCode)?;
        self.count -= width;
        self.bits = rest;
        Ok(code as u16)
    }
}

fn collect(
    input: &[u8],
    limit: usize,
    mut run: impl FnMut(&[u8], &mut [u8]) -> BufferResult,
) -> Result<Vec<u8>, LzwError> {
    let mut pos = 0;
    let mut data = Vec::new();
    let mut output = [0; 4096];
    loop {
        let r = run(&input[pos..], &mut output);
        pos += r.consumed_in;
        if r.consumed_out > limit - data.len() {
            return Err(LzwError::OutputLimit);
        }
        data.extend_from_slice(&output[..r.consumed_out]);
        match r.status? {
            LzwStatus::Done => return Ok(data),
            LzwStatus::NoProgress => return Err(LzwError::MissingEndCode),
            LzwStatus::Ok => (),
        }
    }
}

pub mod decode;
pub mod encode;
