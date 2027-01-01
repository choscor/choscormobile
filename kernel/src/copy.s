.section .text.memcpy, "ax"
.global memcpy
memcpy:
    mov     x3, x0
copy_blocks:
    subs    x2, x2, #32
    b.lo    copy_rest
    ldp     x4, x5, [x1], #16
    ldp     x6, x7, [x1], #16
    stp     x4, x5, [x3], #16
    stp     x6, x7, [x3], #16
    b       copy_blocks
copy_rest:
    adds    x2, x2, #32
    b.eq    copy_done
copy_words:
    subs    x2, x2, #8
    b.lo    copy_last_bytes
    ldr     x4, [x1], #8
    str     x4, [x3], #8
    b       copy_words
copy_last_bytes:
    adds    x2, x2, #8
    b.eq    copy_done
copy_bytes:
    ldrb    w4, [x1], #1
    strb    w4, [x3], #1
    subs    x2, x2, #1
    b.ne    copy_bytes
copy_done:
    ret

.section .text.memset, "ax"
.global memset
memset:
    mov     x3, x0
    and     x1, x1, #0xff
    mov     x4, #0x0101010101010101
    mul     x4, x1, x4
fill_blocks:
    subs    x2, x2, #32
    b.lo    fill_rest
    stp     x4, x4, [x3], #16
    stp     x4, x4, [x3], #16
    b       fill_blocks
fill_rest:
    adds    x2, x2, #32
    b.eq    fill_done
fill_bytes:
    strb    w4, [x3], #1
    subs    x2, x2, #1
    b.ne    fill_bytes
fill_done:
    ret
