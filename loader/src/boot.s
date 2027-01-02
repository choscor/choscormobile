.equ PREFERRED_PLACE, 8 << 20
.equ PAGES_OF_4_KIB, 1 << 1
.equ STARTS_ANYWHERE, 1 << 3
.equ ADDRESS_TO_MOVE, 1027

.section .text.boot, "ax"
.global _start
_start:
    b       start_loader
    .long   0
    .quad   PREFERRED_PLACE
    .quad   __loader_bytes
    .quad   PAGES_OF_4_KIB | STARTS_ANYWHERE
    .quad   0
    .quad   0
    .quad   0
    .ascii  "ARM"
    .byte   0x64
    .long   0

start_loader:
    mov     x19, x0
    adrp    x0, __loader_start
    add     x0, x0, :lo12:__loader_start
    adrp    x1, __addresses_to_move_start
    add     x1, x1, :lo12:__addresses_to_move_start
    adrp    x2, __addresses_to_move_end
    add     x2, x2, :lo12:__addresses_to_move_end
move_next_address:
    cmp     x1, x2
    b.eq    addresses_are_moved
    ldp     x3, x4, [x1], #16
    ldr     x5, [x1], #8
    cmp     x4, #ADDRESS_TO_MOVE
    b.ne    stay_stopped
    add     x5, x5, x0
    str     x5, [x0, x3]
    b       move_next_address
stay_stopped:
    wfe
    b       stay_stopped
addresses_are_moved:
    dsb     sy
    adrp    x0, __stack_top
    add     x0, x0, :lo12:__stack_top
    mov     sp, x0
    mov     x29, xzr
    mov     x30, xzr
    mov     x0, x19
    bl      choose_system
    mov     x19, x0
    mov     x20, x1
    ic      iallu
    dsb     sy
    isb
    mov     x0, x20
    br      x19
