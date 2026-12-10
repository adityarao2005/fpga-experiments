use core::fmt;

use crate::mmio::{read_volatile, write_volatile};



pub struct JtagUart {
    base: usize,
}

impl JtagUart {

    pub const unsafe fn new(base: usize) -> Self {
        Self { base }
    }

    pub fn write_byte(&mut self, byte: u8) {
        while unsafe { read_volatile(self.base + 4) >> 16 == 0 } {
            core::hint::spin_loop();
        }

        unsafe {
            write_volatile(self.base, byte as u32);
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_byte(byte);
        }
    }
}

impl fmt::Write for JtagUart {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_bytes(s.as_bytes());
        Ok(())
    }
}