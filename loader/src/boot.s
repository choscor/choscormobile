.equ SYSTEM_START, 0x40200000

.section .text.boot, "ax"
.global _start
_start:
    ldr     x0, =__stack_top
    mov     sp, x0
    mov     x29, xzr
    mov     x30, xzr
    bl      choose_system
    ic      iallu
    dsb     sy
    isb
    ldr     x0, =SYSTEM_START
    br      x0
