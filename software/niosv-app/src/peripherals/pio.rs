use crate::mmio::{read_volatile, write_volatile};

pub struct Pio {
    base: usize,
}

impl Pio {
    
    pub const unsafe fn new(base: usize) -> Self {
        Pio { base }
    }

    pub fn read(&self) -> u32 {
        unsafe { read_volatile(self.base) }
    }

    pub fn write(&mut self, value: u32) {
        unsafe { write_volatile(self.base, value) }
    }
}