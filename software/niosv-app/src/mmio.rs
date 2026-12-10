#[inline]
pub unsafe fn read_volatile(address: usize) -> u32 {
    unsafe { core::ptr::read_volatile(address as *const u32) }
}

#[inline]
pub unsafe fn write_volatile(address: usize, value: u32) {
    unsafe {
        core::ptr::write_volatile(address as *mut u32, value);
    }
}
