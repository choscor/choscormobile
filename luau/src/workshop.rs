use alloc::alloc::{alloc, dealloc};
use core::alloc::Layout;
use core::ffi::c_void;
use core::ptr;

#[repr(C, align(16))]
struct Header {
    newer: *mut Self,
    older: *mut Self,
    size: usize,
}

impl Header {
    const fn layout(size: usize) -> Option<Layout> {
        match Layout::from_size_align(size, align_of::<Self>()) {
            Ok(layout) => Some(layout),
            Err(_) => None,
        }
    }

    unsafe fn free(header: *mut Self) {
        if let Some(layout) = Self::layout(unsafe { (*header).size }) {
            unsafe { dealloc(header.cast(), layout) };
        }
    }
}

#[repr(C)]
pub struct Workshop {
    newest: *mut Header,
    memory_left: usize,
    requests_left: u64,
}

impl Workshop {
    pub const fn new(memory: usize, requests: u64) -> Self {
        Self {
            newest: ptr::null_mut(),
            memory_left: memory,
            requests_left: requests,
        }
    }

    pub const fn is_worn_out(&self) -> bool {
        self.requests_left == 0
    }

    fn admit(&mut self, size: usize) -> Option<()> {
        let memory_left = self.memory_left.checked_sub(size)?;
        self.requests_left = self.requests_left.checked_sub(1)?;
        self.memory_left = memory_left;
        Some(())
    }

    unsafe fn link(&mut self, header: *mut Header) {
        unsafe {
            (*header).older = self.newest;
            if let Some(newest) = self.newest.as_mut() {
                newest.newer = header;
            }
        }
        self.newest = header;
    }

    unsafe fn unlink(&mut self, header: *mut Header) {
        unsafe {
            let (newer, older) = ((*header).newer, (*header).older);
            if let Some(older) = older.as_mut() {
                older.newer = newer;
            }
            if let Some(newer) = newer.as_mut() {
                newer.older = older;
            } else {
                self.newest = older;
            }
            self.memory_left += (*header).size;
        }
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        while !self.newest.is_null() {
            let header = self.newest;
            unsafe {
                self.unlink(header);
                Header::free(header);
            }
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn choscormobile_workshop_take(
    workshop: *mut Workshop,
    size: usize,
) -> *mut c_void {
    let layout = size
        .checked_add(size_of::<Header>())
        .and_then(Header::layout);
    let Some(layout) = layout else {
        return ptr::null_mut();
    };
    let mut workshop = unsafe { workshop.as_mut() };
    if let Some(workshop) = &mut workshop
        && workshop.admit(layout.size()).is_none()
    {
        return ptr::null_mut();
    }
    let header = unsafe { alloc(layout) }.cast::<c_void>().cast::<Header>();
    if header.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        header.write(Header {
            newer: ptr::null_mut(),
            older: ptr::null_mut(),
            size: layout.size(),
        });
        if let Some(workshop) = workshop {
            workshop.link(header);
        }
        header.add(1).cast()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn choscormobile_workshop_return(
    workshop: *mut Workshop,
    block: *mut c_void,
) {
    if block.is_null() {
        return;
    }
    unsafe {
        let header = block.cast::<Header>().sub(1);
        if let Some(workshop) = workshop.as_mut() {
            workshop.unlink(header);
        }
        Header::free(header);
    }
}
