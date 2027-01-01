#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_sound::control::{Order, SUCCEEDED, buffers_with_device};
use choscormobile_sound::layout::{
    BUFFERS, CONTROL_AVAILABLE, CONTROL_ENTRIES, CONTROL_USED, DESCRIPTORS_PER_BUFFER,
    INDEX_OFFSET, MESSAGE, PLAY_AVAILABLE, PLAY_ENTRIES, PLAY_USED, RESPONSE, RING_OFFSET,
    SAMPLES_PER_BUFFER, STREAMS,
};
use choscormobile_sound::tone::{Player, Tone};
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::kernel::{Slot, receive, reply, start_device, wait_for_notice};
use choscormobile_user::layout::{SOUND_REQUESTS, SOUND_RESULTS, SOUND_SAMPLES};
use choscormobile_user::sound::{IS_PLAYING, PLAY, SILENCE};
use core::sync::atomic::{Ordering, fence};

const REQUESTS: Slot = Slot(0);

choscormobile_user::program!(main);

struct Speaker {
    works: bool,
    orders: u16,
    buffers: u16,
    player: Option<Player>,
}

fn main(_: u64) {
    let mut speaker = Speaker {
        works: load::<u64>(SOUND_RESULTS + STREAMS) > 0,
        orders: 0,
        buffers: 0,
        player: None,
    };
    loop {
        let request = receive(REQUESTS);
        if request.status == Status::Completed {
            let [kind, tone, ..] = request.message.0;
            let answer = match kind {
                PLAY => Tone::from_number(tone).is_some_and(|tone| speaker.play(tone)),
                SILENCE => speaker.fall_silent(),
                IS_PLAYING => speaker.player.is_some(),
                _ => false,
            };
            reply(Message([u64::from(answer), 0, 0, 0]));
        }
        speaker.go_on();
    }
}

impl Speaker {
    fn play(&mut self, tone: Tone) -> bool {
        self.fall_silent();
        let is_ready = self.order(Order::Describe) && self.order(Order::Prepare);
        if is_ready {
            self.player = Some(Player::new(tone));
            self.fill_buffers();
            if !self.order(Order::Start) {
                self.fall_silent();
            }
        }
        self.player.is_some()
    }

    fn fall_silent(&mut self) -> bool {
        if self.player.take().is_some() {
            self.order(Order::Stop);
            self.order(Order::Release);
            self.works &= self.wait_until(|speaker| speaker.waiting_buffers() == Some(0));
        }
        self.works
    }

    fn go_on(&mut self) {
        if self.player.is_none() {
            return;
        }
        self.fill_buffers();
        match self.waiting_buffers() {
            Some(0) => {
                self.fall_silent();
            }
            Some(_) => {}
            None => {
                self.works = false;
                self.player = None;
            }
        }
    }

    fn waiting_buffers(&self) -> Option<u16> {
        let returned = load::<u16>(SOUND_RESULTS + PLAY_USED + INDEX_OFFSET);
        buffers_with_device(self.buffers, returned)
    }

    fn fill_buffers(&mut self) {
        let Some(waiting) = self.waiting_buffers() else {
            return;
        };
        let before = self.buffers;
        for _ in waiting..BUFFERS {
            let Some(player) = &mut self.player else {
                break;
            };
            let Some(first) = player.next() else {
                break;
            };
            let buffer = self.buffers % BUFFERS;
            let samples =
                SOUND_SAMPLES + usize::from(buffer) * SAMPLES_PER_BUFFER * size_of::<i16>();
            store(samples, first);
            for place in 1..SAMPLES_PER_BUFFER {
                store(
                    samples + place * size_of::<i16>(),
                    player.next().unwrap_or(0),
                );
            }
            let entry = usize::from(self.buffers % PLAY_ENTRIES) * size_of::<u16>();
            store(
                SOUND_REQUESTS + PLAY_AVAILABLE + RING_OFFSET + entry,
                buffer * DESCRIPTORS_PER_BUFFER,
            );
            self.buffers = self.buffers.wrapping_add(1);
        }
        if self.buffers != before {
            fence(Ordering::Release);
            store(SOUND_REQUESTS + PLAY_AVAILABLE + INDEX_OFFSET, self.buffers);
            self.works &= start_device() == Status::Completed;
        }
    }

    fn order(&mut self, order: Order) -> bool {
        if !self.works {
            return false;
        }
        for (place, word) in order.words().into_iter().enumerate() {
            store(SOUND_REQUESTS + MESSAGE + place * size_of::<u32>(), word);
        }
        let entry = usize::from(self.orders % CONTROL_ENTRIES) * size_of::<u16>();
        store(
            SOUND_REQUESTS + CONTROL_AVAILABLE + RING_OFFSET + entry,
            order.first_descriptor(),
        );
        self.orders = self.orders.wrapping_add(1);
        fence(Ordering::Release);
        store(
            SOUND_REQUESTS + CONTROL_AVAILABLE + INDEX_OFFSET,
            self.orders,
        );
        self.works = start_device() == Status::Completed
            && self.wait_until(|speaker| {
                load::<u16>(SOUND_RESULTS + CONTROL_USED + INDEX_OFFSET) == speaker.orders
            });
        fence(Ordering::Acquire);
        self.works && load::<u32>(SOUND_RESULTS + RESPONSE) == SUCCEEDED
    }

    fn wait_until(&self, is_done: impl Fn(&Self) -> bool) -> bool {
        let give_up = ticks() + ticks_per_second();
        while !is_done(self) {
            if wait_for_notice(REQUESTS, give_up) != Status::Notified {
                return is_done(self);
            }
        }
        true
    }
}

fn load<Value: Copy>(address: usize) -> Value {
    unsafe { (address as *const Value).read_volatile() }
}

fn store<Value>(address: usize, value: Value) {
    unsafe { (address as *mut Value).write_volatile(value) };
}
