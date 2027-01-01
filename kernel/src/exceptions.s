.equ CONTEXT_SIZE, 288
.equ SYNCHRONOUS, 0
.equ INTERRUPT, 1
.equ UNEXPECTED, 2

.macro from_kernel
    .balign 0x80
    b       kernel_fault
.endm

.macro from_user reason
    .balign 0x80
    sub     sp, sp, #CONTEXT_SIZE
    stp     x0, x1, [sp, #0]
    mov     x1, #\reason
    b       save_user_context
.endm

.section .text.exceptions, "ax"
.balign 0x800
.global exception_vectors
exception_vectors:
    from_kernel
    from_kernel
    from_kernel
    from_kernel
    from_kernel
    from_kernel
    from_kernel
    from_kernel
    from_user SYNCHRONOUS
    from_user INTERRUPT
    from_user UNEXPECTED
    from_user UNEXPECTED
    from_user UNEXPECTED
    from_user UNEXPECTED
    from_user UNEXPECTED
    from_user UNEXPECTED

save_user_context:
    stp     x2, x3, [sp, #16]
    stp     x4, x5, [sp, #32]
    stp     x6, x7, [sp, #48]
    stp     x8, x9, [sp, #64]
    stp     x10, x11, [sp, #80]
    stp     x12, x13, [sp, #96]
    stp     x14, x15, [sp, #112]
    stp     x16, x17, [sp, #128]
    stp     x18, x19, [sp, #144]
    stp     x20, x21, [sp, #160]
    stp     x22, x23, [sp, #176]
    stp     x24, x25, [sp, #192]
    stp     x26, x27, [sp, #208]
    stp     x28, x29, [sp, #224]
    mrs     x2, sp_el0
    mrs     x3, elr_el1
    mrs     x4, spsr_el1
    stp     x30, x2, [sp, #240]
    stp     x3, x4, [sp, #256]
    mrs     x2, tpidr_el0
    stp     x2, xzr, [sp, #272]
    mov     x0, sp
    mov     x29, xzr
    bl      handle_user_exception

restore_user_context:
    ldr     x2, [sp, #272]
    msr     tpidr_el0, x2
    ldp     x3, x4, [sp, #256]
    ldp     x30, x2, [sp, #240]
    msr     spsr_el1, x4
    msr     elr_el1, x3
    msr     sp_el0, x2
    ldp     x28, x29, [sp, #224]
    ldp     x26, x27, [sp, #208]
    ldp     x24, x25, [sp, #192]
    ldp     x22, x23, [sp, #176]
    ldp     x20, x21, [sp, #160]
    ldp     x18, x19, [sp, #144]
    ldp     x16, x17, [sp, #128]
    ldp     x14, x15, [sp, #112]
    ldp     x12, x13, [sp, #96]
    ldp     x10, x11, [sp, #80]
    ldp     x8, x9, [sp, #64]
    ldp     x6, x7, [sp, #48]
    ldp     x4, x5, [sp, #32]
    ldp     x2, x3, [sp, #16]
    ldp     x0, x1, [sp, #0]
    add     sp, sp, #CONTEXT_SIZE
    eret

.global enter_first_process
enter_first_process:
    ldr     x1, =__stack_top
    sub     x1, x1, #CONTEXT_SIZE
    mov     sp, x1
    mov     x2, #CONTEXT_SIZE
copy_context:
    sub     x2, x2, #16
    add     x5, x0, x2
    ldp     x3, x4, [x5]
    add     x5, x1, x2
    stp     x3, x4, [x5]
    cbnz    x2, copy_context
    b       restore_user_context

kernel_fault:
    ldr     x0, =fault_stack_top
    mov     sp, x0
    mrs     x0, esr_el1
    mrs     x1, elr_el1
    mrs     x2, far_el1
    mov     x29, xzr
    mov     x30, xzr
    b       handle_kernel_fault

.section .bss.fault_stack, "aw", @nobits
.balign 16
    .skip   8192
fault_stack_top:
