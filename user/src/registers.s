.section .text.registers, "ax"
.global hold_registers_until
hold_registers_until:
    sub     sp, sp, #96
    stp     x19, x20, [sp, #0]
    stp     x21, x22, [sp, #16]
    stp     x23, x24, [sp, #32]
    stp     x25, x26, [sp, #48]
    stp     x27, x28, [sp, #64]
    stp     x29, x30, [sp, #80]
    mov     x3, #4099
    mov     x4, #4100
    mov     x5, #4101
    mov     x6, #4102
    mov     x7, #4103
    mov     x8, #4104
    mov     x9, #4105
    mov     x10, #4106
    mov     x11, #4107
    mov     x12, #4108
    mov     x13, #4109
    mov     x14, #4110
    mov     x15, #4111
    mov     x16, #4112
    mov     x17, #4113
    mov     x18, #4114
    mov     x19, #4115
    mov     x20, #4116
    mov     x21, #4117
    mov     x22, #4118
    mov     x23, #4119
    mov     x24, #4120
    mov     x25, #4121
    mov     x26, #4122
    mov     x27, #4123
    mov     x28, #4124
    mov     x29, #4125
    mov     x30, #4126
1:  isb
    mrs     x1, cntvct_el0
    cmp     x1, x0
    b.lo    1b
    mov     x0, #1
    mov     x2, #4099
    cmp     x3, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4100
    cmp     x4, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4101
    cmp     x5, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4102
    cmp     x6, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4103
    cmp     x7, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4104
    cmp     x8, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4105
    cmp     x9, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4106
    cmp     x10, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4107
    cmp     x11, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4108
    cmp     x12, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4109
    cmp     x13, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4110
    cmp     x14, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4111
    cmp     x15, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4112
    cmp     x16, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4113
    cmp     x17, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4114
    cmp     x18, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4115
    cmp     x19, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4116
    cmp     x20, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4117
    cmp     x21, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4118
    cmp     x22, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4119
    cmp     x23, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4120
    cmp     x24, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4121
    cmp     x25, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4122
    cmp     x26, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4123
    cmp     x27, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4124
    cmp     x28, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4125
    cmp     x29, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4126
    cmp     x30, x2
    csel    x0, x0, xzr, eq
    ldp     x19, x20, [sp, #0]
    ldp     x21, x22, [sp, #16]
    ldp     x23, x24, [sp, #32]
    ldp     x25, x26, [sp, #48]
    ldp     x27, x28, [sp, #64]
    ldp     x29, x30, [sp, #80]
    add     sp, sp, #96
    ret

.global fill_registers_and_loop
fill_registers_and_loop:
    mov     x0, #-1
    mov     x1, #-1
    mov     x2, #-1
    mov     x3, #-1
    mov     x4, #-1
    mov     x5, #-1
    mov     x6, #-1
    mov     x7, #-1
    mov     x8, #-1
    mov     x9, #-1
    mov     x10, #-1
    mov     x11, #-1
    mov     x12, #-1
    mov     x13, #-1
    mov     x14, #-1
    mov     x15, #-1
    mov     x16, #-1
    mov     x17, #-1
    mov     x18, #-1
    mov     x19, #-1
    mov     x20, #-1
    mov     x21, #-1
    mov     x22, #-1
    mov     x23, #-1
    mov     x24, #-1
    mov     x25, #-1
    mov     x26, #-1
    mov     x27, #-1
    mov     x28, #-1
    mov     x29, #-1
    mov     x30, #-1
    b       fill_registers_and_loop
