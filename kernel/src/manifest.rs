use crate::board;
use crate::programs::{ATTACKER, CONSOLE, ECHO, Program, REFEREE};
use choscormobile_kcore::capability::{Badge, Capability, EndpointId};
use choscormobile_kcore::paging::PhysicalPage;

const CONSOLE_ENDPOINT: EndpointId = EndpointId(0);
const ECHO_ENDPOINT: EndpointId = EndpointId(1);
const FIRST_ATTACKER_ENDPOINT: u8 = 2;
const ATTACKERS: u8 = 15;
const CONSOLE_DEVICE_ADDRESS: u64 = 0x1000_0000;
const SMALL_QUOTA: u16 = 32;
const REFEREE_QUOTA: u16 = 128;

pub struct DeviceWindow {
    pub address: u64,
    pub device: PhysicalPage,
}

pub struct Entry {
    pub name: &'static str,
    pub program: &'static Program,
    pub argument: u64,
    pub quota: u16,
    pub device: Option<DeviceWindow>,
}

pub fn for_each_entry(mut start: impl FnMut(&Entry, &[Capability])) {
    start(
        &Entry {
            name: "console",
            program: &CONSOLE,
            argument: 0,
            quota: SMALL_QUOTA,
            device: Some(DeviceWindow {
                address: CONSOLE_DEVICE_ADDRESS,
                device: board::SERIAL_PORT,
            }),
        },
        &[receive(CONSOLE_ENDPOINT)],
    );
    start(
        &Entry {
            name: "echo",
            program: &ECHO,
            argument: 0,
            quota: SMALL_QUOTA,
            device: None,
        },
        &[receive(ECHO_ENDPOINT)],
    );
    for number in 0..ATTACKERS {
        start(
            &Entry {
                name: "attacker",
                program: &ATTACKER,
                argument: u64::from(number),
                quota: SMALL_QUOTA,
                device: None,
            },
            &[receive(attacker_endpoint(number))],
        );
    }
    let mut granted = [Capability::Empty; 3 + ATTACKERS as usize];
    granted[0] = send(CONSOLE_ENDPOINT);
    granted[1] = Capability::PowerOff;
    granted[2] = send(ECHO_ENDPOINT);
    for number in 0..ATTACKERS {
        granted[3 + usize::from(number)] = send(attacker_endpoint(number));
    }
    start(
        &Entry {
            name: "referee",
            program: &REFEREE,
            argument: 0,
            quota: REFEREE_QUOTA,
            device: None,
        },
        &granted,
    );
}

const fn attacker_endpoint(number: u8) -> EndpointId {
    EndpointId(FIRST_ATTACKER_ENDPOINT + number)
}

const fn receive(endpoint: EndpointId) -> Capability {
    Capability::Receive { endpoint }
}

const fn send(endpoint: EndpointId) -> Capability {
    Capability::Send {
        endpoint,
        badge: Badge(0),
    }
}
