#[must_use]
pub const fn name_in_controller(core_address: u64) -> u32 {
    let [own, cluster, group, _, top, ..] = core_address.to_le_bytes();
    u32::from_le_bytes([own, cluster, group, top])
}

#[must_use]
pub const fn call_by_address(core_address: u64) -> u64 {
    let [own, cluster, group, _, top, ..] = core_address.to_le_bytes();
    (top as u64) << 48
        | ((own / 16) as u64) << 44
        | (group as u64) << 32
        | (cluster as u64) << 16
        | 1 << (own % 16)
}
