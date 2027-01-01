use core::ffi::{c_char, c_void};
use core::marker::{PhantomData, PhantomPinned};

#[repr(C)]
pub struct Engine {
    opaque: [u8; 0],
    stays_on_its_thread: PhantomData<(*mut u8, PhantomPinned)>,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Text {
    pub start: *const c_char,
    pub length: usize,
}

pub type Print = unsafe extern "C" fn(*mut c_void, *const c_char, usize);

pub type Move = unsafe extern "C" fn(*mut c_void, usize, usize) -> *mut c_void;

unsafe extern "C" {
    pub fn choscormobile_engine_new(
        memory: usize,
        move_block: Move,
        print: Print,
        context: *mut c_void,
    ) -> *mut Engine;
    pub fn choscormobile_engine_free(engine: *mut Engine);
    pub fn choscormobile_engine_load(
        engine: *mut Engine,
        name: Text,
        bytecode: Text,
        output: *mut Text,
    ) -> bool;
    pub fn choscormobile_engine_call(
        engine: *mut Engine,
        module: Text,
        entry: Text,
        argument: Text,
        steps: u64,
        output: *mut Text,
    ) -> bool;
    #[cfg(not(target_os = "none"))]
    pub fn choscormobile_compile(source: Text, length: *mut usize) -> *mut c_char;
    #[cfg(not(target_os = "none"))]
    pub fn choscormobile_compile_free(bytecode: *mut c_char);
    pub fn choscormobile_engine_memory(engine: *const Engine) -> usize;
}

impl Text {
    pub const EMPTY: Self = Self {
        start: c"".as_ptr(),
        length: 0,
    };

    pub const unsafe fn bytes<'a>(self) -> &'a [u8] {
        unsafe { core::slice::from_raw_parts(self.start.cast(), self.length) }
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        text.as_bytes().into()
    }
}

impl From<&[u8]> for Text {
    fn from(bytes: &[u8]) -> Self {
        Self {
            start: bytes.as_ptr().cast(),
            length: bytes.len(),
        }
    }
}
