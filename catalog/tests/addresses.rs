use choscormobile_catalog::describe_addresses;
use std::net::{Ipv4Addr, Ipv6Addr};

#[test]
fn an_address_is_empty_until_the_phone_has_one() {
    let (v4, v6) = (Ipv4Addr::new(10, 0, 2, 15), Ipv6Addr::LOCALHOST);
    assert_eq!(describe_addresses(None, None), "addresses\t\t\n");
    assert_eq!(
        describe_addresses(Some(v4), None),
        "addresses\t10.0.2.15\t\n"
    );
    assert_eq!(describe_addresses(None, Some(v6)), "addresses\t\t::1\n");
}
