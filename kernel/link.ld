ENTRY(_start)

RAM_START = 0x40000000;
DEVICE_TREE_SPACE = 2M;

SECTIONS
{
    . = RAM_START + DEVICE_TREE_SPACE;
    __image_start = .;

    .text   : { *(.text.boot) *(.text .text.*) }
    .rodata : ALIGN(4K) { *(.rodata .rodata.*) }
    .data   : ALIGN(4K) { *(.data .data.*) }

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
