.section .text.boot, "ax"
.global _start
_start:
    isb
    mrs     x19, cntvct_el0

    adrp    x0, __stack_top
    add     x0, x0, :lo12:__stack_top
    mov     sp, x0

    adrp    x0, __bss_start
    add     x0, x0, :lo12:__bss_start
    adrp    x1, __bss_end
    add     x1, x1, :lo12:__bss_end
clear_bss:
    cmp     x0, x1
    b.hs    enter_rust
    stp     xzr, xzr, [x0], #16
    b       clear_bss

enter_rust:
    mov     x0, x19
    mov     x29, xzr
    mov     x30, xzr
    b       kernel_main
