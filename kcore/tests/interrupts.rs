use choscormobile_kcore::interrupts::{call_by_address, name_in_controller};

#[test]
fn a_core_is_named_and_called_by_every_part_of_its_address() {
    for (address, name, call) in [
        (0x00_0000_0000, 0x0000_0000, 0x0000_0000_0000_0001),
        (0x00_0000_0003, 0x0000_0003, 0x0000_0000_0000_0008),
        (0x00_0000_0700, 0x0000_0700, 0x0000_0000_0007_0001),
        (0x02_0005_0411, 0x0205_0411, 0x0002_1005_0004_0002),
    ] {
        assert_eq!(name_in_controller(address), name);
        assert_eq!(call_by_address(address), call);
    }
}
