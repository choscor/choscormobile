#![no_std]

pub mod attack;
pub mod button;
pub mod clock;
pub mod dice;
pub mod disk;
pub mod drivers;
pub mod echo;
pub mod heap;
pub mod hostile;
pub mod kernel;
pub mod layout;
pub mod mutiny;
pub mod network;
pub mod pages;
pub mod registers;
pub mod screen;
pub mod shared;
pub mod shell;
pub mod sound;
pub mod store;
pub mod text;
pub mod texts;
pub mod thread;
pub mod touch;
pub mod updates;

use core::panic::PanicInfo;

#[macro_export]
macro_rules! program {
    ($main:path) => {
        #[unsafe(no_mangle)]
        extern "C" fn _start(argument: u64) -> ! {
            let main: fn(u64) = $main;
            main(argument);
            $crate::kernel::exit()
        }
    };
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    kernel::exit()
}
