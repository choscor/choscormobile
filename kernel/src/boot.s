// All the assembly needed to reach Rust. Rust code needs a stack and a zeroed
// .bss before it can run, so these steps cannot be written in Rust.
//
// On entry: one CPU running, MMU and caches off, interrupts masked.

.section .text.boot, "ax"
.global _start
_start:
    // 0. Note the time, so the kernel can report how long booting took.
    isb
    mrs     x19, cntvct_el0

    // 1. Point the stack at the region reserved in link.ld.
    adrp    x0, __stack_top
    add     x0, x0, :lo12:__stack_top
    mov     sp, x0

    // 2. Clear .bss.
    adrp    x0, __bss_start
    add     x0, x0, :lo12:__bss_start
    adrp    x1, __bss_end
    add     x1, x1, :lo12:__bss_end
1:  cmp     x0, x1
    b.hs    2f
    stp     xzr, xzr, [x0], #16
    b       1b

    // 3. Enter Rust with the start time as the argument. It never returns.
2:  mov     x0, x19
    mov     x29, xzr
    mov     x30, xzr
    b       kernel_main
