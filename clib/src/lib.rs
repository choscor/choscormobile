#![no_std]
#![cfg(any(target_os = "none", test))]
#![expect(clippy::float_arithmetic)]

mod format;
#[cfg(target_arch = "aarch64")]
mod jump;
mod number;
#[cfg(test)]
mod tests;
mod text;

#[cfg(target_os = "none")]
pub use phone::run_constructors;

#[cfg(target_os = "none")]
mod phone {
    use core::ffi::c_long;
    use core::ptr::addr_of;
    use core::sync::atomic::{AtomicBool, Ordering};

    type Constructor = extern "C" fn();

    static HAS_STARTED: AtomicBool = AtomicBool::new(false);

    unsafe extern "C" {
        static __init_array_start: [Constructor; 0];
        static __init_array_end: [Constructor; 0];
    }

    pub fn run_constructors() {
        if HAS_STARTED.swap(true, Ordering::Relaxed) {
            return;
        }
        let constructors = addr_of!(__init_array_start).cast::<Constructor>()
            ..addr_of!(__init_array_end).cast::<Constructor>();
        let count =
            (constructors.end.addr() - constructors.start.addr()) / size_of::<Constructor>();
        unsafe { core::slice::from_raw_parts(constructors.start, count) }
            .iter()
            .for_each(|constructor| constructor());
    }

    #[unsafe(no_mangle)]
    extern "C" fn abort() -> ! {
        panic!("the app engine gave up");
    }

    #[unsafe(no_mangle)]
    const extern "C" fn clock() -> c_long {
        0
    }

    #[unsafe(no_mangle)]
    const extern "C" fn time(_result: *mut c_long) -> c_long {
        0
    }
}
