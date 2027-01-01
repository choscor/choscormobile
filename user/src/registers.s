.arch_extension fp
.arch_extension simd

.section .text.registers, "ax"
.global hold_registers_until
hold_registers_until:
    sub     sp, sp, #160
    stp     x19, x20, [sp, #0]
    stp     x21, x22, [sp, #16]
    stp     x23, x24, [sp, #32]
    stp     x25, x26, [sp, #48]
    stp     x27, x28, [sp, #64]
    stp     x29, x30, [sp, #80]
    stp     d8, d9, [sp, #96]
    stp     d10, d11, [sp, #112]
    stp     d12, d13, [sp, #128]
    stp     d14, d15, [sp, #144]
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
    dup     v0.2d, x3
    dup     v1.2d, x4
    dup     v2.2d, x5
    dup     v3.2d, x6
    dup     v4.2d, x7
    dup     v5.2d, x8
    dup     v6.2d, x9
    dup     v7.2d, x10
    dup     v8.2d, x11
    dup     v9.2d, x12
    dup     v10.2d, x13
    dup     v11.2d, x14
    dup     v12.2d, x15
    dup     v13.2d, x16
    dup     v14.2d, x17
    dup     v15.2d, x18
    dup     v16.2d, x19
    dup     v17.2d, x20
    dup     v18.2d, x21
    dup     v19.2d, x22
    dup     v20.2d, x23
    dup     v21.2d, x24
    dup     v22.2d, x25
    dup     v23.2d, x26
    dup     v24.2d, x27
    dup     v25.2d, x28
    dup     v26.2d, x29
    dup     v27.2d, x3
    dup     v28.2d, x4
    dup     v29.2d, x5
    dup     v30.2d, x6
    dup     v31.2d, x7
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
    mov     x2, #4099
    mov     x1, v0.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v0.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4100
    mov     x1, v1.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v1.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4101
    mov     x1, v2.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v2.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4102
    mov     x1, v3.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v3.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4103
    mov     x1, v4.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v4.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4104
    mov     x1, v5.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v5.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4105
    mov     x1, v6.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v6.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4106
    mov     x1, v7.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v7.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4107
    mov     x1, v8.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v8.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4108
    mov     x1, v9.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v9.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4109
    mov     x1, v10.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v10.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4110
    mov     x1, v11.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v11.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4111
    mov     x1, v12.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v12.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4112
    mov     x1, v13.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v13.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4113
    mov     x1, v14.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v14.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4114
    mov     x1, v15.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v15.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4115
    mov     x1, v16.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v16.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4116
    mov     x1, v17.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v17.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4117
    mov     x1, v18.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v18.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4118
    mov     x1, v19.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v19.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4119
    mov     x1, v20.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v20.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4120
    mov     x1, v21.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v21.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4121
    mov     x1, v22.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v22.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4122
    mov     x1, v23.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v23.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4123
    mov     x1, v24.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v24.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4124
    mov     x1, v25.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v25.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4125
    mov     x1, v26.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v26.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4099
    mov     x1, v27.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v27.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4100
    mov     x1, v28.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v28.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4101
    mov     x1, v29.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v29.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4102
    mov     x1, v30.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v30.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x2, #4103
    mov     x1, v31.d[1]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    mov     x1, v31.d[0]
    cmp     x1, x2
    csel    x0, x0, xzr, eq
    ldp     d8, d9, [sp, #96]
    ldp     d10, d11, [sp, #112]
    ldp     d12, d13, [sp, #128]
    ldp     d14, d15, [sp, #144]
    ldp     x19, x20, [sp, #0]
    ldp     x21, x22, [sp, #16]
    ldp     x23, x24, [sp, #32]
    ldp     x25, x26, [sp, #48]
    ldp     x27, x28, [sp, #64]
    ldp     x29, x30, [sp, #80]
    add     sp, sp, #160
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
    movi    v0.2d, #0xffffffffffffffff
    movi    v1.2d, #0xffffffffffffffff
    movi    v2.2d, #0xffffffffffffffff
    movi    v3.2d, #0xffffffffffffffff
    movi    v4.2d, #0xffffffffffffffff
    movi    v5.2d, #0xffffffffffffffff
    movi    v6.2d, #0xffffffffffffffff
    movi    v7.2d, #0xffffffffffffffff
    movi    v8.2d, #0xffffffffffffffff
    movi    v9.2d, #0xffffffffffffffff
    movi    v10.2d, #0xffffffffffffffff
    movi    v11.2d, #0xffffffffffffffff
    movi    v12.2d, #0xffffffffffffffff
    movi    v13.2d, #0xffffffffffffffff
    movi    v14.2d, #0xffffffffffffffff
    movi    v15.2d, #0xffffffffffffffff
    movi    v16.2d, #0xffffffffffffffff
    movi    v17.2d, #0xffffffffffffffff
    movi    v18.2d, #0xffffffffffffffff
    movi    v19.2d, #0xffffffffffffffff
    movi    v20.2d, #0xffffffffffffffff
    movi    v21.2d, #0xffffffffffffffff
    movi    v22.2d, #0xffffffffffffffff
    movi    v23.2d, #0xffffffffffffffff
    movi    v24.2d, #0xffffffffffffffff
    movi    v25.2d, #0xffffffffffffffff
    movi    v26.2d, #0xffffffffffffffff
    movi    v27.2d, #0xffffffffffffffff
    movi    v28.2d, #0xffffffffffffffff
    movi    v29.2d, #0xffffffffffffffff
    movi    v30.2d, #0xffffffffffffffff
    movi    v31.2d, #0xffffffffffffffff
    b       fill_registers_and_loop
