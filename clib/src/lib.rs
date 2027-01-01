#![no_std]
#![cfg(any(target_os = "none", test))]

mod format;
#[cfg(target_arch = "aarch64")]
mod jump;
mod number;
#[cfg(test)]
mod tests;
mod text;

#[cfg(target_os = "none")]
mod phone {
    use core::ffi::c_long;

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
