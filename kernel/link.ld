/* Memory layout for QEMU's `virt` board, whose RAM starts at 0x4000_0000.
 * QEMU puts the device tree at the start of RAM, so the image starts 2 MiB in. */
ENTRY(_start)

SECTIONS
{
    . = 0x40200000;
    __image_start = .;

    .text   : { *(.text.boot) *(.text .text.*) }
    .rodata : ALIGN(4K) { *(.rodata .rodata.*) }
    .data   : ALIGN(4K) { *(.data .data.*) }

    /* 16-byte aligned at both ends: boot.s clears it 16 bytes at a time. */
    .bss (NOLOAD) : ALIGN(16)
    {
        __bss_start = .;
        *(.bss .bss.*) *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    }

    .stack (NOLOAD) : ALIGN(16)
    {
        . += 64K;
        __stack_top = .;
    }
    __image_end = .;

    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}
