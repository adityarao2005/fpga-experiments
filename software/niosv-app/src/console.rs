use core::fmt;

use crate::{hardware::JTAG_UART_BASE, peripherals::jtag_uart::JtagUart};

pub fn _print(args: fmt::Arguments) {
    use core::fmt::Write;
    let mut uart = unsafe { JtagUart::new(JTAG_UART_BASE) };
    uart.write_fmt(args).unwrap();
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {
        $crate::console::_print(format_args!($($arg)*));
    };
}

#[macro_export]
macro_rules! println {
    () => {
        print!("\n");
    };
    ($($arg:tt)*) => {
        $crate::print!("{}\n", format_args!($($arg)*));
    };
}
