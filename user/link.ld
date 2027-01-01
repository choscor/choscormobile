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
    .data : { *(.data .data.*) } :variables
    .bss : { *(.bss .bss.*) *(COMMON) } :variables

    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}
