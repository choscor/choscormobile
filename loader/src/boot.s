.section .text.boot, "ax"
.global _start
_start:
    mov     x1, x0
    ldr     x0, =__stack_top
    mov     sp, x0
    mov     x29, xzr
    mov     x30, xzr
    mov     x0, x1
    bl      choose_system
    mov     x19, x0
    ic      iallu
    dsb     sy
    isb
    br      x19
