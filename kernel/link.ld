KERNEL_OFFSET = 0xFFFFFF8000000000;
RAM_START = 0x40000000;
DEVICE_TREE_SPACE = 2M;

ENTRY(_start_physical)

SECTIONS
{
    . = KERNEL_OFFSET + RAM_START + DEVICE_TREE_SPACE;
    __image_start = .;

    .text : AT(ADDR(.text) - KERNEL_OFFSET)
    {
        *(.text.boot) *(.text .text.*)
        . = ALIGN(4K);
    }
    __text_end = .;

    .rodata : AT(ADDR(.rodata) - KERNEL_OFFSET)
    {
        *(.rodata .rodata.*)
        . = ALIGN(4K);
    }
    __rodata_end = .;

    .data : AT(ADDR(.data) - KERNEL_OFFSET)
    {
        *(.data .data.*)
        . = ALIGN(16);
    }

    .bss (NOLOAD) : AT(ADDR(.bss) - KERNEL_OFFSET) ALIGN(16)
    {
        __bss_start = .;
        *(.bss .bss.*) *(COMMON)
        . = ALIGN(4K);
        __bss_end = .;
    }

    .stack_guard (NOLOAD) : AT(ADDR(.stack_guard) - KERNEL_OFFSET)
    {
        . += 4K;
    }

    .stack (NOLOAD) : AT(ADDR(.stack) - KERNEL_OFFSET)
    {
        __stack_start = .;
        . += 64K;
        __stack_top = .;
    }

    .other_stacks (NOLOAD) : AT(ADDR(.other_stacks) - KERNEL_OFFSET) ALIGN(4K)
    {
        __other_stacks_start = .;
        . += 7 * (4K + 16K);
    }
    __image_end = .;

    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}

kernel_tables_physical = kernel_tables - KERNEL_OFFSET;
_start_physical = _start - KERNEL_OFFSET;
_start_other_core_physical = _start_other_core - KERNEL_OFFSET;
