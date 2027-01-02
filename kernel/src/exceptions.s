.equ CONTEXT_SIZE, 288
.equ TABLES_OUTSIDE, 280
.equ ADDRESS_BITS, 48
.equ SYNCHRONOUS, 0
.equ INTERRUPT, 1
.equ UNEXPECTED, 2

.macro from_kernel
    .balign 0x80
    b       kernel_fault
.endm

.equ KEEP_HISTORY, 0
.equ REPLACE_HISTORY, 1
.equ CLEAR_HISTORY, 2
.equ HISTORY_ROUNDS_SHIFT, 8

.macro use_kernel_tables
    .if KERNEL_HAS_OWN_TABLES
    msr     tpidrro_el0, x0
    mrs     x0, ttbr1_el1
    ubfx    x0, x0, #0, #ADDRESS_BITS
    sub     x0, x0, #(TABLE_OUTSIDE * 4096)
    msr     ttbr1_el1, x0
    isb
    mrs     x0, tpidrro_el0
    msr     tpidrro_el0, xzr
    .endif
.endm

.macro from_user reason, history
    .balign 0x80
    use_kernel_tables
    sub     sp, sp, #CONTEXT_SIZE
    stp     x0, x1, [sp, #0]
    .if \history == REPLACE_HISTORY
    mrs     x0, tpidr_el1
    lsr     x0, x0, #HISTORY_ROUNDS_SHIFT
1:  b       2f
2:  subs    x0, x0, #1
    b.ne    1b
    dsb     nsh
    isb
    .elseif \history == CLEAR_HISTORY
    hint    #22
    isb
    .endif
    mov     x1, #\reason
    b       save_user_context
.endm

.arch_extension fp
.arch_extension simd

.section .text.exceptions, "ax"
.if KERNEL_HAS_OWN_TABLES
.balign 4096
.else
.balign 0x800
.endif
.global seen_by_processes_start
seen_by_processes_start:
.macro vectors history
    .rept 8
    from_kernel
    .endr
    from_user SYNCHRONOUS, \history
    from_user INTERRUPT, \history
    .rept 6
    from_user UNEXPECTED, \history
    .endr
.endm

.balign 0x800
.global exception_vectors
exception_vectors:
    vectors KEEP_HISTORY

.balign 0x800
.global exception_vectors_that_replace_history
exception_vectors_that_replace_history:
    vectors REPLACE_HISTORY

.balign 0x800
.global exception_vectors_that_clear_history
exception_vectors_that_clear_history:
    vectors CLEAR_HISTORY

.balign 0x80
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
    .if KERNEL_HAS_OWN_TABLES
    ldp     x0, x1, [sp, #0]
    msr     tpidrro_el0, x1
    ldr     x1, [sp, #TABLES_OUTSIDE]
    add     sp, sp, #CONTEXT_SIZE
    msr     ttbr1_el1, x1
    isb
    mrs     x1, tpidrro_el0
    msr     tpidrro_el0, xzr
    .else
    ldp     x0, x1, [sp, #0]
    add     sp, sp, #CONTEXT_SIZE
    .endif
    eret

.if KERNEL_HAS_OWN_TABLES
.global look_with_tables
look_with_tables:
    mrs     x2, ttbr1_el1
    msr     ttbr1_el1, x1
    isb
    at      s1e1r, x0
    isb
    mrs     x0, par_el1
    msr     ttbr1_el1, x2
    isb
    ret
.endif

.global enter_first_process
enter_first_process:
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

.global switch_vector_registers
switch_vector_registers:
    stp     q0, q1, [x0, #0]
    stp     q2, q3, [x0, #32]
    stp     q4, q5, [x0, #64]
    stp     q6, q7, [x0, #96]
    stp     q8, q9, [x0, #128]
    stp     q10, q11, [x0, #160]
    stp     q12, q13, [x0, #192]
    stp     q14, q15, [x0, #224]
    stp     q16, q17, [x0, #256]
    stp     q18, q19, [x0, #288]
    stp     q20, q21, [x0, #320]
    stp     q22, q23, [x0, #352]
    stp     q24, q25, [x0, #384]
    stp     q26, q27, [x0, #416]
    stp     q28, q29, [x0, #448]
    stp     q30, q31, [x0, #480]
    mrs     x2, fpcr
    mrs     x3, fpsr
    str     x2, [x0, #512]
    str     x3, [x0, #520]

.global load_vector_registers
load_vector_registers:
    ldp     q0, q1, [x1, #0]
    ldp     q2, q3, [x1, #32]
    ldp     q4, q5, [x1, #64]
    ldp     q6, q7, [x1, #96]
    ldp     q8, q9, [x1, #128]
    ldp     q10, q11, [x1, #160]
    ldp     q12, q13, [x1, #192]
    ldp     q14, q15, [x1, #224]
    ldp     q16, q17, [x1, #256]
    ldp     q18, q19, [x1, #288]
    ldp     q20, q21, [x1, #320]
    ldp     q22, q23, [x1, #352]
    ldp     q24, q25, [x1, #384]
    ldp     q26, q27, [x1, #416]
    ldp     q28, q29, [x1, #448]
    ldp     q30, q31, [x1, #480]
    ldr     x2, [x1, #512]
    ldr     x3, [x1, #520]
    msr     fpcr, x2
    msr     fpsr, x3
    ret

kernel_fault:
    ldr     x0, =fault_stack_top
    mov     sp, x0
    mrs     x0, esr_el1
    mrs     x1, elr_el1
    mrs     x2, far_el1
    mov     x29, xzr
    mov     x30, xzr
    b       handle_kernel_fault

.if KERNEL_HAS_OWN_TABLES
.ltorg
.balign 4096
.endif
.global seen_by_processes_end
seen_by_processes_end:

.section .bss.fault_stack, "aw", @nobits
.balign 16
    .skip   8192
fault_stack_top:
