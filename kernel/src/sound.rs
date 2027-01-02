use crate::manifest::{SOUND_DESCRIPTORS, SOUND_REQUESTS, SOUND_RESULTS, SOUND_SAMPLES};
use crate::memory::clear_page;
use crate::virtio::{Device, Direction, Kind, Queue, store};
use choscormobile_sound::control::FIRST_STREAM;
use choscormobile_sound::layout::{
    BUFFER_BYTES, BUFFERS, CONTROL_AVAILABLE, CONTROL_ENTRIES, CONTROL_USED,
    DESCRIPTORS_PER_BUFFER, LONG_BYTES, LONG_CHAIN, MESSAGE, OUTCOME_BYTES, OUTCOMES,
    PLAY_AVAILABLE, PLAY_DESCRIPTORS, PLAY_ENTRIES, PLAY_USED, RESPONSE, RESPONSE_BYTES,
    SHORT_BYTES, SHORT_CHAIN, STREAM, STREAM_BYTES, STREAMS,
};

const NO_FEATURES: u32 = 0;
const CONTROL_QUEUE: u32 = 0;
const PLAY_QUEUE: u32 = 2;

static SPEAKER: Device = Device::absent();

pub fn restart() {
    SPEAKER.stop();
    for region in [
        SOUND_REQUESTS,
        SOUND_RESULTS,
        SOUND_DESCRIPTORS,
        SOUND_SAMPLES,
    ] {
        region.pages().for_each(clear_page);
    }
    let [requests, results, descriptors] = [SOUND_REQUESTS, SOUND_RESULTS, SOUND_DESCRIPTORS]
        .map(|region| region.first_page().address());
    let at = |page: u64, offset: usize| page + offset as u64;
    let control = Queue {
        entries: CONTROL_ENTRIES,
        descriptors,
        available: at(requests, CONTROL_AVAILABLE),
        used: at(results, CONTROL_USED),
    };
    for (first, bytes) in [(LONG_CHAIN, LONG_BYTES), (SHORT_CHAIN, SHORT_BYTES)] {
        let message = at(requests, MESSAGE);
        control.describe(
            first,
            message,
            bytes,
            Direction::DeviceReads,
            Some(first + 1),
        );
        let response = at(results, RESPONSE);
        control.describe(
            first + 1,
            response,
            RESPONSE_BYTES,
            Direction::DeviceWrites,
            None,
        );
    }
    let play = Queue {
        entries: PLAY_ENTRIES,
        descriptors: at(descriptors, PLAY_DESCRIPTORS),
        available: at(requests, PLAY_AVAILABLE),
        used: at(results, PLAY_USED),
    };
    (0..BUFFERS).for_each(|buffer| describe_buffer(&play, buffer, requests, results));
    store(at(requests, STREAM), FIRST_STREAM);
    SPEAKER.start(
        Kind::Sound,
        NO_FEATURES,
        &[(CONTROL_QUEUE, &control), (PLAY_QUEUE, &play)],
    );
    let streams = SPEAKER.first_setting() >> 32;
    store(at(results, STREAMS), streams);
}

fn describe_buffer(queue: &Queue, buffer: u16, requests: u64, results: u64) {
    let number = usize::from(buffer);
    let first = buffer * DESCRIPTORS_PER_BUFFER;
    let samples = SOUND_SAMPLES.first_page().address() + (number * BUFFER_BYTES) as u64;
    let outcome = results + (OUTCOMES + number * OUTCOME_BYTES) as u64;
    queue.describe(
        first,
        requests + STREAM as u64,
        STREAM_BYTES,
        Direction::DeviceReads,
        Some(first + 1),
    );
    queue.describe(
        first + 1,
        samples,
        BUFFER_BYTES,
        Direction::DeviceReads,
        Some(first + 2),
    );
    queue.describe(
        first + 2,
        outcome,
        OUTCOME_BYTES,
        Direction::DeviceWrites,
        None,
    );
}

pub fn stop() {
    SPEAKER.stop();
}

pub fn look_at_requests() -> bool {
    SPEAKER.look_at_queue(CONTROL_QUEUE) && SPEAKER.look_at_queue(PLAY_QUEUE)
}

pub fn take_interrupt(slot: usize) -> bool {
    SPEAKER.take_interrupt(slot)
}

pub fn listen_again() {
    SPEAKER.listen_again();
}
