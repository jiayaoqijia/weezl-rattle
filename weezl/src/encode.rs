// SPDX-License-Identifier: GPL-3.0-only
use crate::{collect, progress, BitOrder, BufferResult, Config, LzwError, Register, LIMIT};

pub struct Encoder {
    cfg: Config,
    table: Vec<(u16, u8)>,
    current: u16,
    reg: Register,
    finishing: bool,
    sealed: bool,
}
impl Encoder {
    pub fn new(order: BitOrder, size: u8) -> Result<Self, LzwError> {
        Self::init(Config::new(order, size, false)?)
    }
    pub fn with_tiff_size_switch(order: BitOrder, size: u8) -> Result<Self, LzwError> {
        Self::init(Config::new(order, size, true)?)
    }
    fn init(cfg: Config) -> Result<Self, LzwError> {
        let mut reg = Register::default();
        reg.push(cfg, cfg.clear, cfg.width(0, false)?)?;
        Ok(Self {
            cfg,
            table: Vec::new(),
            current: cfg.clear,
            reg,
            finishing: false,
            sealed: false,
        })
    }
    pub fn reset(&mut self) {
        let c = self.cfg;
        self.table.clear();
        self.current = c.clear;
        self.reg = Register {
            bits: c.clear as u64,
            count: c.size + 1,
        };
        self.finishing = false;
        self.sealed = false;
    }
    /// Declare the next input suffix final. Retry with the unconsumed suffix
    /// until Done. Calling finish again does not write another end marker.
    pub fn finish(&mut self) {
        self.finishing = true;
    }

    pub fn encode(&mut self, input: &[u8]) -> Result<Vec<u8>, LzwError> {
        self.encode_bounded(input, LIMIT)
    }
    pub fn encode_bounded(&mut self, input: &[u8], limit: usize) -> Result<Vec<u8>, LzwError> {
        self.finish();
        collect(input, limit, |src, dst| self.encode_bytes(src, dst))
    }

    pub fn encode_bytes(&mut self, input: &[u8], output: &mut [u8]) -> BufferResult {
        let (mut i, mut n) = (0, 0);
        let result = self.run(input, output, &mut i, &mut n);
        progress(i, n, result)
    }

    fn run(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        i: &mut usize,
        n: &mut usize,
    ) -> Result<bool, LzwError> {
        let c = self.cfg;
        loop {
            if self.sealed && self.reg.count == 0 {
                return Ok(true);
            }
            if *n == output.len() {
                return Ok(false);
            }
            if self.reg.count >= 8 {
                output[*n] = self.reg.pop(c, 8)? as u8;
                *n += 1;
                continue;
            }
            if self.sealed {
                output[*n] = lzw_bits::pad(self.reg.bits, self.reg.count, c.msb)
                    .ok_or(LzwError::InvalidCode)? as u8;
                self.reg = Register::default();
                *n += 1;
                return Ok(true);
            }
            let used = self.table.len();
            if *i == input.len() {
                if !self.finishing {
                    return Ok(false);
                }
                if self.current != c.clear {
                    self.reg.push(c, self.current, c.width(used, true)?)?;
                }
                self.reg.push(c, c.clear + 1, c.width(used, false)?)?;
                self.sealed = true;
                continue;
            }
            let (word, emit, reset) =
                lzw_encode::step(&mut self.table, c.clear, self.current, input[*i])
                    .ok_or(LzwError::InvalidCode)?;
            if emit {
                self.reg.push(c, self.current, c.width(used, true)?)?;
                if reset {
                    self.reg.push(c, c.clear, 12)?;
                }
            }
            self.current = word;
            *i += 1;
        }
    }
}
