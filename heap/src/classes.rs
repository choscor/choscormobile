pub const SMALLEST: usize = 16;
pub const LARGEST_SMALL: usize = 2048;
pub const CLASSES: usize = 24;
pub const STEP_OF_LARGE: usize = 1024;

const _: () = assert!(class_of(LARGEST_SMALL).0 == CLASSES - 1);

#[must_use]
pub const fn class_of(size: usize) -> (usize, usize) {
    if size <= SMALLEST * 4 {
        let steps = size.div_ceil(SMALLEST);
        let steps = if steps == 0 { 1 } else { steps };
        return (steps - 1, steps * SMALLEST);
    }
    let doubling = (size - 1).ilog2();
    let step = 1 << (doubling - 2);
    let quarter = (size - (1 << doubling)).div_ceil(step);
    let class = (doubling as usize - 6) * 4 + 3 + quarter;
    (class, (1 << doubling) + quarter * step)
}
