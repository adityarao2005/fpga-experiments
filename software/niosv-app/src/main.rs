#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(any(target_os = "none", test)))]
fn main() {
    panic!("niosv-app requires the bare-metal Nios V target");
}

pub mod console;
pub mod hardware;
pub mod mmio;
pub mod peripherals;

#[cfg(target_os = "none")]
mod firmware {
    use core::panic::PanicInfo;
    use riscv_rt::entry;

    use crate::{
        hardware::{LEDS_BASE, SWITCHES_BASE},
        peripherals::pio::Pio,
        println,
    };

    #[entry]
    fn main() -> ! {
        let mut leds = unsafe { Pio::new(LEDS_BASE) };
        let switches = unsafe { Pio::new(SWITCHES_BASE) };

        println!("Hello from Nios V!");

        loop {
            leds.write(switches.read());
        }
    }

    #[panic_handler]
    fn panic(_: &PanicInfo) -> ! {
        loop {
            core::hint::spin_loop();
        }
    }
}
