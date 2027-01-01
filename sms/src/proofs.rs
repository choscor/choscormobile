use crate::address::Address;
use crate::alphabet::{octets_for, read_septet, write_septet};
use crate::body::{Body, MOST_SEPTETS};
use crate::coding::Scheme;
use crate::header::Header;
use crate::reader::Reader;
use crate::time::Moment;

const ADDRESS: usize = 12;
const BODY: usize = 12;
const HEADER: usize = 12;

#[kani::proof]
#[kani::unwind(22)]
fn any_address_is_read_or_refused() {
    let octets: [u8; ADDRESS] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= ADDRESS);
    let address = Address::decode(&mut Reader(&octets[..length]));
    let kind = kind_of(address.as_ref());
    kani::cover!(kind == 0);
    kani::cover!(kind == 1);
    kani::cover!(kind == 2);
    kani::cover!(kind == 3);
}

#[inline(never)]
const fn kind_of(address: Option<&Address>) -> u8 {
    match address {
        Some(Address::International(_)) => 0,
        Some(Address::Local(_)) => 1,
        Some(Address::Name(_)) => 2,
        None => 3,
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn any_short_body_is_read_or_refused() {
    let octets: [u8; BODY] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= BODY);
    let coding = Scheme::from_octet(kani::any()).coding;
    let body = Body::decode(&mut Reader(&octets[..length]), coding, kani::any());
    if let Some(body) = &body {
        let index: usize = kani::any();
        kani::assume(index <= MOST_SEPTETS);
        kani::cover!(body.unit(index).is_some());
    }
    kani::cover!(body.is_none());
}

#[kani::proof]
#[kani::unwind(8)]
fn any_header_gives_only_possible_places() {
    let elements: [u8; HEADER] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= HEADER);
    let header = Header::decode(&elements[..length]);
    if let Some(place) = header.place {
        assert!(1 <= place.number && place.number <= place.parts);
    }
    kani::cover!(header.place.is_some());
    kani::cover!(header.place.is_none());
}

#[kani::proof]
fn any_septet_is_read_back_and_leaves_the_others_alone() {
    const LENGTH: usize = octets_for(MOST_SEPTETS);
    let mut octets = [0; LENGTH];
    let (one, other): (usize, usize) = (kani::any(), kani::any());
    kani::assume(one < MOST_SEPTETS && other < MOST_SEPTETS && one != other);
    let (first, second) = (kani::any::<u8>() & 0x7F, kani::any::<u8>() & 0x7F);
    assert!(write_septet(&mut octets, one, first).is_some());
    assert!(write_septet(&mut octets, other, second).is_some());
    assert!(read_septet(&octets, one) == Some(first));
    assert!(read_septet(&octets, other) == Some(second));
    kani::cover!(one + 1 == other);
}

#[kani::proof]
#[kani::unwind(13)]
fn any_date_is_refused_or_inside_the_century() {
    let moment = Moment::decode(kani::any());
    if let Some(moment) = moment {
        assert!(moment.unix_seconds >= 946_684_800 - 14 * 3600);
        assert!(moment.unix_seconds < 4_102_444_800 + 14 * 3600);
    }
    kani::cover!(moment.is_some());
    kani::cover!(moment.is_none());
}
