use crate::paging::UserAccess;
use vstd::prelude::*;

verus! {

pub open spec fn is_page_address(address: u64) -> bool {
    &&& address & 0xFFFu64 == 0
    &&& address < 0x1_0000_0000_0000u64
}

pub open spec fn is_user_address(address: u64) -> bool {
    &&& address as int % 4096 == 0
    &&& 0x1_0000u64 <= address < 0x40_0000_0000u64
}

pub open spec fn is_valid_word(word: u64) -> bool {
    word & 1u64 == 1u64
}

pub open spec fn is_table_word(word: u64) -> bool {
    word & 3u64 == 3u64
}

pub open spec fn target_in(word: u64) -> u64 {
    word & 0x0000_FFFF_FFFF_F000u64
}

pub open spec fn lets_write(word: u64) -> bool {
    word & 0x80u64 == 0u64
}

pub open spec fn lets_processes_execute(word: u64) -> bool {
    word & 0x40_0000_0000_0000u64 == 0u64
}

pub open spec fn is_a_page_for_processes(word: u64) -> bool {
    &&& word & 3u64 == 3u64
    &&& word & 0x40u64 == 0x40u64
    &&& word & 0x800u64 == 0x800u64
    &&& word & 0x20_0000_0000_0000u64 == 0x20_0000_0000_0000u64
    &&& !(lets_write(word) && lets_processes_execute(word))
}

pub open spec fn index_for(level: int, address: int) -> int {
    if level == 1 {
        address / 0x4000_0000 % 512
    } else if level == 2 {
        address / 0x20_0000 % 512
    } else {
        address / 4096 % 512
    }
}

pub proof fn a_shift_is_a_division(level: u32, address: u64)
    requires
        1 <= level <= 3,
    ensures
        address >> ((12 + 9 * (3 - level)) as u32) == if level == 1 {
            address / 0x4000_0000
        } else if level == 2 {
            address / 0x20_0000
        } else {
            address / 4096
        },
{
    assert(address >> 30u32 == address / 0x4000_0000) by (bit_vector);
    assert(address >> 21u32 == address / 0x20_0000) by (bit_vector);
    assert(address >> 12u32 == address / 4096) by (bit_vector);
}

pub proof fn pages_have_their_own_places(one: int, other: int)
    requires
        0 <= one < 0x80_0000_0000,
        0 <= other < 0x80_0000_0000,
    ensures
        one / 4096 == other / 4096 <==> {
            &&& index_for(1, one) == index_for(1, other)
            &&& index_for(2, one) == index_for(2, other)
            &&& index_for(3, one) == index_for(3, other)
        },
{
}

impl UserAccess {
    pub open spec fn is_given_by(self, word: u64) -> bool {
        &&& lets_write(word) <==> self is ReadWrite || self is Device
        &&& lets_processes_execute(word) <==> self is Execute
    }
}

pub open spec fn holds_only_access_bits(bits: u64) -> bool {
    &&& bits & 0x0000_FFFF_FFFF_F003u64 == 0
    &&& bits & 0x40u64 == 0x40u64
    &&& bits & 0x800u64 == 0x800u64
    &&& bits & 0x20_0000_0000_0000u64 == 0x20_0000_0000_0000u64
    &&& !(lets_write(bits) && lets_processes_execute(bits))
}

pub proof fn a_page_address_has_no_other_bits(address: u64)
    ensures
        address & !0x0000_FFFF_FFFF_F000u64 == 0 <==> is_page_address(address),
{
    assert(address & !0x0000_FFFF_FFFF_F000u64 == 0 <==> (address & 0xFFFu64 == 0 && address
        < 0x1_0000_0000_0000u64)) by (bit_vector);
}

pub proof fn a_target_is_a_page_address(word: u64)
    ensures
        is_page_address(target_in(word)),
{
    assert((word & 0x0000_FFFF_FFFF_F000u64) & 0xFFFu64 == 0) by (bit_vector);
    assert((word & 0x0000_FFFF_FFFF_F000u64) < 0x1_0000_0000_0000u64) by (bit_vector);
}

pub proof fn a_valid_word_is_not_empty()
    ensures
        !is_valid_word(0),
{
    assert(0u64 & 1u64 == 0u64) by (bit_vector);
}

pub proof fn a_word_keeps_its_target(target: u64, bits: u64)
    requires
        is_page_address(target),
    ensures
        is_table_word(target | 3),
        is_valid_word(target | 3),
        target_in(target | 3) == target,
        holds_only_access_bits(bits) ==> {
            let word = target | bits | 3;
            &&& is_valid_word(word)
            &&& target_in(word) == target
            &&& is_a_page_for_processes(word)
            &&& lets_write(word) == lets_write(bits)
            &&& lets_processes_execute(word) == lets_processes_execute(bits)
        },
{
    assert(target & 0xFFFu64 == 0 && target < 0x1_0000_0000_0000u64 ==> (target | 3) & 1u64 == 1u64
        && (target | 3) & 3u64 == 3u64 && (target | 3) & 0x0000_FFFF_FFFF_F000u64 == target)
        by (bit_vector);
    assert(target & 0xFFFu64 == 0 && target < 0x1_0000_0000_0000u64 && bits
        & 0x0000_FFFF_FFFF_F003u64 == 0 ==> {
        &&& (target | bits | 3) & 1u64 == 1u64
        &&& (target | bits | 3) & 3u64 == 3u64
        &&& (target | bits | 3) & 0x0000_FFFF_FFFF_F000u64 == target
        &&& (target | bits | 3) & 0x40u64 == bits & 0x40u64
        &&& (target | bits | 3) & 0x80u64 == bits & 0x80u64
        &&& (target | bits | 3) & 0x800u64 == bits & 0x800u64
        &&& (target | bits | 3) & 0x20_0000_0000_0000u64 == bits & 0x20_0000_0000_0000u64
        &&& (target | bits | 3) & 0x40_0000_0000_0000u64 == bits & 0x40_0000_0000_0000u64
    }) by (bit_vector);
}

}
