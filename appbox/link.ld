ENTRY(_start)

PHDRS
{
    code PT_LOAD FLAGS(5);
    constants PT_LOAD FLAGS(4);
    variables PT_LOAD FLAGS(6);
}

SECTIONS
{
    . = 0x400000;
    .text : { *(.text .text.*) } :code
    . = ALIGN(4K);
    .rodata : { *(.rodata .rodata.*) } :constants
    . = ALIGN(4K);
    .init_array : {
        PROVIDE_HIDDEN(__init_array_start = .);
        KEEP(*(SORT_BY_INIT_PRIORITY(.init_array.*) .init_array))
        PROVIDE_HIDDEN(__init_array_end = .);
    } :constants
    . = ALIGN(4K);
    .data : { *(.data .data.*) } :variables
    .bss : { *(.bss .bss.*) *(COMMON) } :variables

    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}
