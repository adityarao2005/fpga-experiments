#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(any(target_os = "none", test)))]
fn main() {
    panic!("niosv-app requires the bare-metal Nios V target");
}

#[cfg(target_os = "none")]
mod firmware {
    use core::panic::PanicInfo;
    use riscv_rt::entry;

    #[entry]
    fn main() -> ! {
        loop {
            core::hint::spin_loop();
        }
    }

    #[panic_handler]
    fn panic(_: &PanicInfo) -> ! {
        loop {
            core::hint::spin_loop();
        }
    }
}
