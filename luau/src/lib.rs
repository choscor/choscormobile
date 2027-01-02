#![no_std]

extern crate alloc;

mod ffi;
#[cfg(test)]
mod tests;
mod workshop;

use alloc::alloc::{alloc, dealloc, realloc};
use alloc::borrow::ToOwned as _;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::alloc::Layout;
use core::ffi::{c_char, c_void};
use core::fmt;
use core::ptr::{self, NonNull};
use workshop::Workshop;

const ALIGNMENT: usize = 16;
const LONGEST_LOG: usize = 64 * 1024;
const LONGEST_SOURCE: usize = 256 << 10;
const COMPILER_MEMORY: usize = 8 << 20;
const COMPILER_REQUESTS: u64 = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub memory: usize,
    pub steps: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

pub struct Engine {
    raw: NonNull<ffi::Engine>,
    steps: u64,
    log: NonNull<String>,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl core::error::Error for Error {}

impl Engine {
    pub fn new(limits: Limits) -> Result<Self, Error> {
        #[cfg(target_os = "none")]
        choscormobile_clib::run_constructors();
        let log = NonNull::from(Box::leak(Box::new(String::new())));
        let context = log.as_ptr().cast();
        let raw =
            unsafe { ffi::choscormobile_engine_new(limits.memory, move_block, print, context) };
        if let Some(raw) = NonNull::new(raw) {
            Ok(Self {
                raw,
                steps: limits.steps,
                log,
            })
        } else {
            drop(unsafe { Box::from_raw(log.as_ptr()) });
            Err(Error(
                "there is not enough memory to start the app".to_owned(),
            ))
        }
    }

    pub fn add(&mut self, name: &str, source: &str) -> Result<(), Error> {
        self.load(name, &compile(source)?)
    }

    pub fn load(&mut self, name: &str, bytecode: &[u8]) -> Result<(), Error> {
        let mut output = ffi::Text::EMPTY;
        let succeeded = unsafe {
            ffi::choscormobile_engine_load(
                self.raw.as_ptr(),
                name.into(),
                bytecode.into(),
                &raw mut output,
            )
        };
        unsafe { finish(succeeded, output) }.map(drop)
    }

    pub fn call(&mut self, module: &str, entry: &str, argument: &[u8]) -> Result<Vec<u8>, Error> {
        let mut output = ffi::Text::EMPTY;
        let succeeded = unsafe {
            ffi::choscormobile_engine_call(
                self.raw.as_ptr(),
                module.into(),
                entry.into(),
                argument.into(),
                self.steps,
                &raw mut output,
            )
        };
        unsafe { finish(succeeded, output) }
    }

    pub fn take_log(&mut self) -> String {
        core::mem::take(unsafe { self.log.as_mut() })
    }

    pub fn collect(&mut self) {
        unsafe { ffi::choscormobile_engine_collect(self.raw.as_ptr()) }
    }

    #[must_use]
    pub fn memory_used(&self) -> usize {
        unsafe { ffi::choscormobile_engine_memory(self.raw.as_ptr()) }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe {
            ffi::choscormobile_engine_free(self.raw.as_ptr());
            drop(Box::from_raw(self.log.as_ptr()));
        }
    }
}

pub fn compile(source: &str) -> Result<Vec<u8>, Error> {
    #[cfg(target_os = "none")]
    choscormobile_clib::run_constructors();
    if source.len() > LONGEST_SOURCE {
        return Err(Error("the source is too long to compile".to_owned()));
    }
    let mut workshop = Workshop::new(COMPILER_MEMORY, COMPILER_REQUESTS);
    let mut output = ffi::Text::EMPTY;
    unsafe { ffi::choscormobile_compile(&raw mut workshop, source.into(), &raw mut output) };
    if output.length == 0 {
        let reason = if workshop.is_worn_out() {
            "work"
        } else {
            "memory"
        };
        return Err(Error(format!(
            "the source takes too much {reason} to compile"
        )));
    }
    Ok(unsafe { output.bytes() }.to_vec())
}

unsafe fn finish(succeeded: bool, output: ffi::Text) -> Result<Vec<u8>, Error> {
    let bytes = unsafe { output.bytes() };
    if succeeded {
        Ok(bytes.to_vec())
    } else {
        Err(Error(String::from_utf8_lossy(bytes).into_owned()))
    }
}

unsafe extern "C" fn move_block(
    block: *mut c_void,
    old_size: usize,
    new_size: usize,
) -> *mut c_void {
    let (Ok(old), Ok(new)) = (
        Layout::from_size_align(old_size, ALIGNMENT),
        Layout::from_size_align(new_size, ALIGNMENT),
    ) else {
        return ptr::null_mut();
    };
    let moved = unsafe {
        match (old_size, new_size) {
            (0, 0) => ptr::null_mut(),
            (0, _) => alloc(new),
            (_, 0) => {
                dealloc(block.cast(), old);
                ptr::null_mut()
            }
            _ => realloc(block.cast(), old, new_size),
        }
    };
    moved.cast()
}

unsafe extern "C" fn print(context: *mut c_void, text: *const c_char, length: usize) {
    let (log, line) = unsafe {
        (
            &mut *context.cast::<String>(),
            ffi::Text {
                start: text,
                length,
            }
            .bytes(),
        )
    };
    if log.len() + line.len() < LONGEST_LOG {
        log.push_str(&String::from_utf8_lossy(line));
        log.push('\n');
    }
}
