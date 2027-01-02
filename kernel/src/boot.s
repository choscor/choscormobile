.equ EL2, 2 << 2
.equ HCR_EL1_IS_64_BIT, 1 << 31
.equ CNTHCTL_EL1_MAY_USE_TIMERS, 0b11
.equ ID_INTERRUPT_REGISTERS, 24
.equ ICC_SRE_EL1_MAY_USE_REGISTERS, 0b1001
.equ SMALLEST_CACHE_LINE_SHIFT, 16
.equ SPSR_EL1_MASKED, 0x3c5
.equ SCTLR_RESERVED_ONES, 0x30c50830
.equ SCTLR_MMU_AND_CACHES_ON, (1 << 0) | (1 << 2) | (1 << 12)
.equ BOOT_DEVICE_BLOCK_LOW, 0x401
.equ BOOT_MEMORY_BLOCK_LOW, 0x705
.equ BLOCK_SHIFT, 21
.equ GIB_SHIFT, 30
.equ ENTRIES, 512
.equ BOOT_TABLE, 0b11
.equ TABLE_OF_THIS_PLACE, 4096
.equ TABLE_OF_BLOCKS, 2 * 4096
.equ MEMORY_ATTRIBUTES, 0xff04
.equ TCR_39_BIT_4K, 0x0000000280000000 | 25 | (25 << 16)
.equ TCR_CACHED_WALKS, (0x35 << 8) | (0x35 << 24)

.section .text.boot, "ax"
.global _start
_start:
    isb
    mov     x25, x0
    mrs     x19, cntvct_el0
    ldr     x21, =__stack_top
    ldr     x22, =kernel_main
    adr     x23, clear_memory
    adrp    x24, _start
    add     x24, x24, :lo12:_start
    ldr     x0, =_start_physical
    sub     x24, x24, x0
    b       drop_to_el1

.global _start_other_core
_start_other_core:
    mov     x19, x0
    mov     x21, x0
    ldr     x22, =other_core_main
    adr     x23, use_boot_table

drop_to_el1:
    mrs     x20, CurrentEL
    cmp     x20, #EL2
    b.ne    at_el1

    mov     x0, #HCR_EL1_IS_64_BIT
    msr     hcr_el2, x0
    mov     x0, #CNTHCTL_EL1_MAY_USE_TIMERS
    msr     cnthctl_el2, x0
    msr     cntvoff_el2, xzr
    mrs     x0, id_aa64pfr0_el1
    ubfx    x0, x0, #ID_INTERRUPT_REGISTERS, #4
    cbz     x0, leave_el2
    mrs     x0, S3_4_C12_C9_5
    mov     x1, #ICC_SRE_EL1_MAY_USE_REGISTERS
    orr     x0, x0, x1
    msr     S3_4_C12_C9_5, x0
    isb
leave_el2:
    mov     x0, #SPSR_EL1_MASKED
    msr     spsr_el2, x0
    adr     x0, at_el1
    msr     elr_el2, x0
    eret

at_el1:
    ldr     x0, =SCTLR_RESERVED_ONES
    msr     sctlr_el1, x0
    isb
    br      x23

clear_memory:
    adrp    x0, __bss_start
    add     x0, x0, :lo12:__bss_start
    adrp    x1, __bss_end
    add     x1, x1, :lo12:__bss_end
    mrs     x2, ctr_el0
    ubfx    x2, x2, #SMALLEST_CACHE_LINE_SHIFT, #4
    mov     x3, #4
    lsl     x2, x3, x2
    sub     x3, x2, #1
    bic     x3, x0, x3
empty_caches:
    dc      civac, x3
    add     x3, x3, x2
    cmp     x3, x1
    b.lo    empty_caches
    dsb     sy
clear_bss:
    cmp     x0, x1
    b.hs    build_boot_table
    stp     xzr, xzr, [x0], #16
    b       clear_bss

build_boot_table:
    adrp    x0, boot_table
    add     x0, x0, :lo12:boot_table
    mov     x3, #BOOT_MEMORY_BLOCK_LOW

    add     x4, x0, #TABLE_OF_THIS_PLACE
    lsr     x5, x0, #GIB_SHIFT
    lsl     x6, x5, #GIB_SHIFT
    orr     x6, x6, x3
    str     x6, [x4, x5, lsl #3]

    mov     x1, #BOOT_DEVICE_BLOCK_LOW
    movk    x1, #0x60, lsl #48
    add     x4, x0, #TABLE_OF_BLOCKS
    orr     x2, x4, #BOOT_TABLE
    stp     x1, x2, [x0]

    ldr     x1, =_start_physical
    lsr     x1, x1, #GIB_SHIFT
    add     x1, x24, x1, lsl #GIB_SHIFT
    orr     x1, x1, x3
    mov     x2, #ENTRIES
plan_blocks:
    str     x1, [x4], #8
    add     x1, x1, #(1 << BLOCK_SHIFT)
    subs    x2, x2, #1
    b.ne    plan_blocks
    dsb     sy

use_boot_table:
    adrp    x0, boot_table
    add     x0, x0, :lo12:boot_table
    ldr     x1, =MEMORY_ATTRIBUTES
    msr     mair_el1, x1
    ldr     x1, =(TCR_39_BIT_4K | TCR_CACHED_WALKS)
    msr     tcr_el1, x1
    msr     ttbr1_el1, x0
    add     x0, x0, #TABLE_OF_THIS_PLACE
    msr     ttbr0_el1, x0
    isb
    tlbi    vmalle1
    ic      iallu
    dsb     nsh
    isb

    ldr     x0, =(SCTLR_RESERVED_ONES | SCTLR_MMU_AND_CACHES_ON)
    msr     sctlr_el1, x0
    isb
    ldr     x0, =at_kernel_address
    br      x0

at_kernel_address:
    mov     sp, x21
    ldr     x0, =exception_vectors
    msr     vbar_el1, x0
    isb
    mov     x0, x19
    lsr     x1, x20, #2
    mov     x2, x24
    mov     x3, x25
    mov     x29, xzr
    mov     x30, xzr
    br      x22

.section .bss.boot_table, "aw", @nobits
.balign 4096
boot_table:
    .skip   3 * 4096
