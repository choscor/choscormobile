LOADER_START = 0x40800000;

ENTRY(_start)

SECTIONS
{
    . = LOADER_START;
    __loader_start = .;

    .text : { *(.text.boot) *(.text .text.*) }
    .rodata : { *(.rodata .rodata.*) }
    .data : { *(.data .data.*) }
    .bss : { *(.bss .bss.*) *(COMMON) }

    .stack (NOLOAD) : ALIGN(16)
    {
        . += 64K;
        __stack_top = .;
    }
    __loader_end = .;

    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}

ASSERT(SIZEOF(.data) == 0 && SIZEOF(.bss) == 0, "the loader keeps no changing memory")
ASSERT(__loader_end <= 0x41000000, "the loader reaches into the kernel's pool")
