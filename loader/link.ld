ENTRY(_start)

SECTIONS
{
    . = 0;
    __loader_start = .;

    .text : { *(.text.boot) *(.text .text.*) }
    .rodata : { *(.rodata .rodata.* .data.rel.ro .data.rel.ro.*) }
    .rela.dyn : ALIGN(8)
    {
        __addresses_to_move_start = .;
        *(.rela.dyn .rela .rela.*)
        __addresses_to_move_end = .;
    }
    .dynamic : { *(.dynamic) }
    .dynsym : { *(.dynsym) }
    .dynstr : { *(.dynstr) }
    .hash : { *(.hash) }
    .gnu.hash : { *(.gnu.hash) }
    .data : { *(.data .data.*) }
    .bss : { *(.bss .bss.*) *(COMMON) }

    .stack (NOLOAD) : ALIGN(16)
    {
        . += 64K;
        __stack_top = .;
    }
    __loader_end = .;
    __loader_bytes = ABSOLUTE(__loader_end - __loader_start);

    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}

ASSERT(SIZEOF(.data) == 0 && SIZEOF(.bss) == 0, "the loader keeps no changing memory")
