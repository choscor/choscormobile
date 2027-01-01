use core::mem::size_of;

#[derive(Clone, Copy)]
#[repr(C, align(16))]
pub struct VectorRegisters {
    registers: [[u64; 2]; 32],
    control: u64,
    status: u64,
}

const _: () = assert!(size_of::<VectorRegisters>() == 528);

unsafe extern "C" {
    fn switch_vector_registers(save: *mut VectorRegisters, load: *const VectorRegisters);
}

impl VectorRegisters {
    pub const EMPTY: Self = Self {
        registers: [[0; 2]; 32],
        control: 0,
        status: 0,
    };

    pub fn save_and_load(save: &mut Self, load: Self) {
        unsafe { switch_vector_registers(save, &raw const load) };
    }
}
