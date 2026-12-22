// SPDX-License-Identifier: GPL-3.0-only
use crate::{collect, progress, BitOrder, BufferResult, Config, LzwError, Register, LIMIT};

pub struct Decoder {
    cfg: Config,
    table: Vec<(u16, u8)>,
    prev: u16,
    reg: Register,
    pending: Vec<u8>,
    repeat: Option<u8>,
    done: bool,
    failed: bool,
}

impl Decoder {
    pub fn new(order: BitOrder, size: u8) -> Result<Self, LzwError> {
        Ok(Self::init(Config::new(order, size, false)?))
    }
    pub fn with_tiff_size_switch(order: BitOrder, size: u8) -> Result<Self, LzwError> {
        Ok(Self::init(Config::new(order, size, true)?))
    }
    fn init(cfg: Config) -> Self {
        Self {
            cfg,
            table: Vec::new(),
            prev: cfg.clear,
            reg: Register::default(),
            pending: Vec::new(),
            repeat: None,
            done: false,
            failed: false,
        }
    }
    pub fn reset(&mut self) {
        *self = Self::init(self.cfg);
    }
    pub fn has_ended(&self) -> bool {
        self.done
    }

    /// Require an end code. Use decode_bytes to recover an unconsumed suffix.
    pub fn decode(&mut self, input: &[u8]) -> Result<Vec<u8>, LzwError> {
        self.decode_bounded(input, LIMIT)
    }
    pub fn decode_bounded(&mut self, input: &[u8], limit: usize) -> Result<Vec<u8>, LzwError> {
        collect(input, limit, |src, dst| self.decode_bytes(src, dst))
    }

    /// Invalid input leaves the decoder failed until reset. Never read the
    /// byte after the one containing the end marker's final bit.
    pub fn decode_bytes(&mut self, input: &[u8], output: &mut [u8]) -> BufferResult {
        let (mut i, mut n) = (0, 0);
        let result = self.run(input, output, &mut i, &mut n);
        if result.is_err() {
            self.failed = true;
        }
        progress(i, n, result)
    }
    fn run(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        i: &mut usize,
        n: &mut usize,
    ) -> Result<bool, LzwError> {
        if self.failed {
            return Err(LzwError::InvalidCode);
        }
        if self.done {
            return Ok(true);
        }
        let c = self.cfg;
        while *n < output.len() {
            if let Some(byte) = self.pending.pop().or_else(|| self.repeat.take()) {
                output[*n] = byte;
                *n += 1;
                continue;
            }
            let width = c.width(self.table.len(), false)?;
            while self.reg.count < width {
                if *i == input.len() {
                    return Ok(false);
                }
                self.reg.push(c, input[*i] as u16, 8)?;
                *i += 1;
            }
            let code = self.reg.pop(c, width)?;
            let (kind, stack, first) = lzw_decode::step(&mut self.table, c.clear, self.prev, code)
                .ok_or(LzwError::InvalidCode)?;
            match kind {
                0 => self.prev = c.clear,
                1 => {
                    self.done = true;
                    return Ok(true);
                }
                _ => {
                    self.prev = code;
                    self.pending = stack;
                    if kind == 3 {
                        self.repeat = Some(first);
                    }
                }
            }
        }
        Ok(false)
    }
}
