use alloc::format;
use alloc::string::{String, ToString as _};
use core::net::{Ipv4Addr, Ipv6Addr};

#[must_use]
pub fn describe_addresses(v4: Option<Ipv4Addr>, v6: Option<Ipv6Addr>) -> String {
    let v4 = v4.map_or_else(String::new, |address| address.to_string());
    let v6 = v6.map_or_else(String::new, |address| address.to_string());
    format!("addresses\t{v4}\t{v6}\n")
}

#[must_use]
pub fn describe_system(version: u32, updates: Option<&str>) -> String {
    format!("system\t{version}\t{}\n", updates.unwrap_or_default())
}
