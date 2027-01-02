#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::attack::{Attack, CHECK_SCRATCH_IS_EMPTY};
use choscormobile_user::button::ButtonService;
use choscormobile_user::clock::{ticks, ticks_per_second, ticks_to_ns};
use choscormobile_user::disk::{BLOCK_BYTES, Disk, SLOTS};
use choscormobile_user::echo::{
    ANSWER_LATE, COUNT_OF_SPINS, OPEN_SESSION, READ_SHARED_WORD, REPORT_ARGUMENT, REPORT_BADGE,
    SPIN_FOREVER,
};
use choscormobile_user::kernel::{
    Slot, call, call_until, call_with_right, create_send_right, drop_right, enter_kernel, freeze,
    give_pages_back, is_stopped, map_memory, map_pages, notify, power_off, random_words, receive,
    receive_until, reply, restart, start_device, stop, thaw, unix_time_ns, wait_for_notice,
    wait_for_stop, yield_now,
};
use choscormobile_user::layout::{
    DELIVERED, DELIVERED_LENGTH, PAGE_SIZE, PRIVATE_VIEW, SCRATCH_PAGES, SECRET_PAGE, SHARED_VIEW,
    SHARED_VIEW_BYTES, SPARE_VIEW,
};
use choscormobile_user::network::{ADDRESS_BYTES, BUFFER_BYTES, BUFFERS, LONGEST, NetworkCard};
use choscormobile_user::registers::registers_survive_interruption;
use choscormobile_user::screen::{HEIGHT, Rectangle, Screen, WIDTH};
use choscormobile_user::sound::{SpeakerService, Tone};
use choscormobile_user::text::Console;
use choscormobile_user::thread::{set_thread_pointer, thread_pointer};
use choscormobile_user::touch::{Phase, Touch, TouchService};
use core::fmt::Write as _;

const CONSOLE: Slot = Slot(0);
const POWER: Slot = Slot(1);
const ECHO: Slot = Slot(2);
const DISPLAY: Slot = Slot(3);
const TOUCH: Slot = Slot(4);
const SPARE: Slot = Slot(5);
const SPARE_SUPERVISION: Slot = Slot(6);
const DISK: Slot = Slot(7);
const DISK_SUPERVISION: Slot = Slot(8);
const FIRST_ATTACKER: u64 = 9;
const PREPARED_BLOCK: u64 = 3;
const PREPARED_WORD: u64 = 0x6D69_7320_6D6F_7266;
const WRITTEN_BLOCK: u64 = 9;
const WRITTEN_WORD: u64 = 0x7070_6120_6D6F_7266;
const FIRST_SUPERVISED: u64 = FIRST_ATTACKER + Attack::ALL.len() as u64;
const OWN_REQUESTS: Slot = Slot(FIRST_SUPERVISED + Attack::ALL.len() as u64);
const BUTTON: Slot = Slot(OWN_REQUESTS.0 + 1);
const SPEAKER: Slot = Slot(BUTTON.0 + 1);
const NETWORK: Slot = Slot(SPEAKER.0 + 1);
const NETWORK_SUPERVISION: Slot = Slot(NETWORK.0 + 1);
const EMPTY_SLOT: Slot = Slot(63);
const TOP_COLORS: [u32; 3] = [0xFFFF_0000, 0xFF00_FF00, 0xFF00_00FF];
const BOTTOM_COLOR: u32 = 0xFFFF_C020;
const EXPECTED_PRESSES: usize = 2;
const MILLISECONDS_BETWEEN_LOOKS: u64 = 20;
const LOOKS_AT_ALARM: u64 = 50;
const SECONDS_OF_MESSAGE: u64 = 3;
const QUESTION_BYTES: usize = 42;
const ASKS: u8 = 1;
const ANSWERS: u8 = 2;
const OWN_NUMBER: [u8; 4] = [10, 0, 2, 15];
const ROUTER_NUMBER: [u8; 4] = [10, 0, 2, 2];
const SECONDS_FOR_ROUTER: u64 = 5;
const ROUNDS_WITH_ROUTER: u16 = 40;
const TOUCH_SECONDS: u64 = 10;
const EXPECTED_TOUCHES: [Touch; 5] = [
    touch(0, Phase::Down, 90, 160),
    touch(1, Phase::Down, 270, 480),
    touch(0, Phase::Move, 180, 320),
    touch(1, Phase::Up, 270, 480),
    touch(0, Phase::Up, 180, 320),
];
const SECRET: u64 = 0x5345_4352_4554_2121;
const DEADLINES: usize = 5;
const SAMPLES: usize = 200;
const ROUND_TRIPS_PER_SAMPLE: u64 = 64;

choscormobile_user::program!(main);

const fn touch(finger: u8, phase: Phase, x: u32, y: u32) -> Touch {
    Touch {
        finger,
        phase,
        x,
        y,
    }
}

struct Checks {
    console: Console,
    all_passed: bool,
}

impl Checks {
    fn record(&mut self, name: impl core::fmt::Display, passed: bool) {
        let verdict = if passed { "ok    " } else { "FAILED" };
        let _ = writeln!(self.console, "  {verdict} {name}");
        self.all_passed &= passed;
    }
}

fn main(_: u64) {
    let mut checks = Checks {
        console: Console(CONSOLE),
        all_passed: true,
    };
    check_messages(&mut checks);
    check_refusals(&mut checks);
    check_passing_rights(&mut checks);
    check_shared_memory(&mut checks);
    check_screen(&mut checks);
    check_deadline(
        &mut checks,
        "a deadline wakes a process while all others wait",
        "late_after_sleep",
    );
    measure_round_trip(&mut checks);
    check_attacks(&mut checks);
    check_shared_memory_is_intact(&mut checks);
    check_reused_memory_is_empty(&mut checks);
    check_restart(&mut checks);
    check_deadline(
        &mut checks,
        "a deadline wakes a process while another is busy",
        "late_while_busy",
    );
    check_mapping_many_pages(&mut checks);
    check_giving_memory_back(&mut checks);
    check_quota(&mut checks);
    check_notices(&mut checks);
    check_supervision(&mut checks);
    check_disk(&mut checks);
    check_network(&mut checks);
    check_real_time(&mut checks);
    check_randomness(&mut checks);
    report_delivery(&mut checks);
    stop(Slot(FIRST_SUPERVISED + Attack::NeverYield as u64));
    check_sound(&mut checks);
    check_touch(&mut checks);
    let verdict = checks.all_passed;
    power_off(POWER, verdict);
}

fn check_messages(checks: &mut Checks) {
    let message = Message([1, u64::MAX, 3, 0x1234_5678_9ABC_DEF0]);
    let answer = call(ECHO, message);
    checks.record(
        "two processes exchange a message",
        answer.status == Status::Completed && answer.message == message,
    );
}

fn check_refusals(checks: &mut Checks) {
    let nothing = Message::default();
    checks.record(
        "calling without a capability is denied",
        call(EMPTY_SLOT, nothing).status == Status::Denied,
    );
    checks.record(
        "receiving with a send-only capability is denied",
        receive(ECHO).status == Status::Denied,
    );
    checks.record(
        "powering off without the capability is denied",
        power_off(EMPTY_SLOT, false) == Status::Denied,
    );
    checks.record(
        "replying to nobody is refused",
        reply(nothing) == Status::NothingToReplyTo,
    );
    checks.record(
        "an unknown kernel call is refused",
        enter_kernel(u64::MAX, 0, nothing).status == Status::UnknownCall,
    );
    let forbidden = [0, 0x5000_0001, 0x40_0000_0000, 0xFFFF_FF80_4020_0000];
    checks.record(
        "mapping memory at a forbidden address is refused",
        forbidden
            .into_iter()
            .all(|address| map_memory(address) == Status::BadAddress),
    );
    checks.record(
        "mapping over existing code is refused",
        map_memory(0x40_0000) == Status::AlreadyMapped,
    );
}

fn check_passing_rights(checks: &mut Checks) {
    let opened = call(ECHO, Message([OPEN_SESSION, 77, 0, 0]));
    let session = opened.right();
    checks.record("a service can hand out a new right", session.is_some());
    let Some(session) = session else { return };
    let report = Message([REPORT_BADGE, 0, 0, 0]);
    checks.record(
        "the new right identifies its holder to the service",
        call(session, report).message.0[0] == 77 && call(ECHO, report).message.0[0] == 0,
    );
    checks.record(
        "a request cannot fill a service's table with rights",
        [EMPTY_SLOT, ECHO, session]
            .into_iter()
            .all(|right| call_with_right(ECHO, Message::default(), right).status == Status::Denied),
    );
    checks.record(
        "a dropped right stops working",
        drop_right(session) == Status::Completed && call(session, report).status == Status::Denied,
    );
    checks.record(
        "a right to send does not allow creating more",
        create_send_right(ECHO, 1).is_none(),
    );
}

fn check_shared_memory(checks: &mut Checks) {
    let words = SHARED_VIEW_BYTES / 8;
    let shared = SHARED_VIEW as *mut u64;
    checks.record(
        "shared memory starts empty",
        (0..words).all(|word| unsafe { shared.add(word).read_volatile() } == 0)
            && unsafe { (PRIVATE_VIEW as *const u64).read_volatile() } == 0,
    );
    for word in 0..words {
        unsafe { shared.add(word).write_volatile(SECRET + word as u64) };
    }
    checks.record(
        "two processes see the same shared memory",
        shared_memory_is_intact(),
    );
    checks.record(
        "shared memory cannot be replaced by other memory",
        map_memory(SHARED_VIEW) == Status::AlreadyMapped,
    );
}

fn check_screen(checks: &mut Checks) {
    let mut screen = Screen(DISPLAY);
    checks.record(
        "the display reports its size",
        screen.size_and_scale() == (WIDTH as u64, HEIGHT as u64, 100),
    );
    for row in 0..HEIGHT {
        for column in 0..WIDTH {
            screen.draw(column, row, TOP_COLORS[column * TOP_COLORS.len() / WIDTH]);
        }
    }
    let dark = screen.turn(false).is_ok() && screen.show(Rectangle::WHOLE) == Ok(false);
    let shown = screen.turn(true).is_ok() && screen.show(Rectangle::WHOLE) == Ok(true);
    checks.record("the display shows nothing while it is off", dark && shown);
    for row in 0..HEIGHT {
        for column in 0..WIDTH {
            screen.draw(column, row, BOTTOM_COLOR);
        }
    }
    let bottom_half = Rectangle {
        top: HEIGHT / 2,
        ..Rectangle::WHOLE
    };
    checks.record(
        "the display accepts a drawing",
        shown && screen.show(bottom_half) == Ok(true),
    );
    let [start, end] = Rectangle::WHOLE.to_words();
    checks.record(
        "the display refuses an area outside the screen",
        [
            (start, end + 1),
            (start, end + (1 << 32)),
            (end, start),
            (u64::MAX, u64::MAX),
        ]
        .into_iter()
        .all(|(start, end)| screen.show_words(start, end) == Ok(false)),
    );
}

fn check_notices(checks: &mut Checks) {
    checks.record(
        "nobody can be notified without a right to send",
        notify(EMPTY_SLOT) == Status::Denied && notify(OWN_REQUESTS) == Status::Denied,
    );
    let long_ago = 1;
    let receives = || receive_until(OWN_REQUESTS, long_ago).status;
    let to_self = create_send_right(OWN_REQUESTS, 0);
    checks.record(
        "a notice waits for its receiver and arrives once",
        to_self.is_some_and(|own| notify(own) == Status::Completed)
            && receives() == Status::Notified
            && receives() == Status::DeadlinePassed,
    );
}

fn check_supervision(checks: &mut Checks) {
    let long_ago = 1;
    let empty = Message::default();
    let notice = || wait_for_notice(OWN_REQUESTS, long_ago);
    let argument_of_spare = || call(SPARE, Message([REPORT_ARGUMENT, 0, 0, 0]));
    checks.record(
        "a process can start stopped",
        is_stopped(SPARE_SUPERVISION) && call(SPARE, empty).status == Status::PeerStopped,
    );
    checks.record(
        "only a supervisor can stop a process or ask whether it stopped",
        stop(SPARE) == Status::Denied && stop(EMPTY_SLOT) == Status::Denied && !is_stopped(SPARE),
    );
    checks.record(
        "a supervisor chooses what a process starts with",
        restart(SPARE_SUPERVISION, 41) == Status::Completed
            && !is_stopped(SPARE_SUPERVISION)
            && argument_of_spare().message.0[0] == 41,
    );
    let late = call(SPARE, Message([ANSWER_LATE, 0, 0, 0]));
    checks.record(
        "a service can wait and still answer its caller",
        late.status == Status::Completed && late.message.0[0] == Status::DeadlinePassed as u64,
    );
    let soon = ticks() + ticks_per_second() / 200;
    let gave_up = call_until(soon, SPARE, Message([ANSWER_LATE, 0, 0, 0]));
    let came_back_at = ticks();
    let next = argument_of_spare();
    checks.record(
        "a caller stops waiting at its deadline, and gets the right answer to its next call",
        gave_up.status == Status::DeadlinePassed
            && came_back_at >= soon
            && next.status == Status::Completed
            && next.message.0[0] == 41,
    );
    checks.record(
        "nobody can wait for notices without the right to receive them",
        wait_for_notice(SPARE, long_ago) == Status::Denied,
    );
    unsafe { (SPARE_VIEW as *mut u64).write_volatile(SECRET) };
    let was_quiet = notice() == Status::DeadlinePassed;
    let is_busy = call(SPARE, Message([SPIN_FOREVER, 0, 0, 0])).status == Status::Completed;
    let has_run = let_others_run();
    yield_now();
    checks.record(
        "a supervisor can freeze a busy process, and it goes on where it was",
        freezes_and_goes_on(),
    );
    checks.record(
        "a supervisor can stop a process that never pauses",
        is_busy
            && has_run
            && stop(SPARE_SUPERVISION) == Status::Completed
            && is_stopped(SPARE_SUPERVISION)
            && call(SPARE, empty).status == Status::PeerStopped,
    );
    checks.record(
        "a supervisor gets one notice when a process stops",
        was_quiet
            && notice() == Status::Notified
            && stop(SPARE_SUPERVISION) == Status::Completed
            && notice() == Status::DeadlinePassed,
    );
    checks.record(
        "a restarted process gets its new argument and an empty picture",
        restart(SPARE_SUPERVISION, 42) == Status::Completed
            && argument_of_spare().message.0[0] == 42
            && unsafe { (SPARE_VIEW as *const u64).read_volatile() } == 0,
    );
}

fn check_disk(checks: &mut Checks) {
    let mut disk = Disk(DISK);
    let blocks = disk.blocks();
    checks.record("the disk reports its size", blocks > WRITTEN_BLOCK + 8);
    checks.record(
        "only the disk driver can start the disk",
        start_device() == Status::Denied,
    );
    let every_word =
        || (0..SLOTS).flat_map(|page| (0..BLOCK_BYTES / 8).map(move |word| (page, word)));
    let wrote = |page: u16, word: usize| WRITTEN_WORD ^ (usize::from(page) * 512 + word) as u64;
    checks.record(
        "the disk reads what was on it",
        disk.read(PREPARED_BLOCK, 1) == Ok(true)
            && (0..BLOCK_BYTES / 8).all(|word| disk.load_word(0, word) == PREPARED_WORD),
    );
    for (page, word) in every_word() {
        disk.store_word(page, word, wrote(page, word));
    }
    let written = disk.write(WRITTEN_BLOCK, SLOTS) == Ok(true) && disk.flush() == Ok(true);
    for (page, word) in every_word() {
        disk.store_word(page, word, 0);
    }
    checks.record(
        "the disk keeps eight blocks written at once",
        written
            && disk.read(WRITTEN_BLOCK, SLOTS) == Ok(true)
            && every_word().all(|(page, word)| disk.load_word(page, word) == wrote(page, word)),
    );
    checks.record(
        "the disk refuses blocks outside it",
        disk.write(blocks, 1) != Ok(true)
            && disk.read(blocks - 1, 2) != Ok(true)
            && disk.read(u64::MAX, 1) != Ok(true)
            && disk.read(0, SLOTS + 1) != Ok(true),
    );
    checks.record(
        "a restarted disk driver starts afresh and reads the same data",
        stop(DISK_SUPERVISION) == Status::Completed
            && disk.read(PREPARED_BLOCK, 1) != Ok(true)
            && restart(DISK_SUPERVISION, 0) == Status::Completed
            && disk.read(WRITTEN_BLOCK + 1, 1) == Ok(true)
            && disk.load_word(0, 5) == wrote(1, 5),
    );
}

fn question_about_router(own: [u8; ADDRESS_BYTES]) -> [u8; QUESTION_BYTES] {
    let mut frame = [0; QUESTION_BYTES];
    let parts: [&[u8]; 7] = [
        &[0xFF; ADDRESS_BYTES],
        &own,
        &[8, 6, 0, 1, 8, 0, 6, 4, 0, ASKS],
        &own,
        &OWN_NUMBER,
        &[0; ADDRESS_BYTES],
        &ROUTER_NUMBER,
    ];
    let bytes = parts.into_iter().flatten();
    for (place, byte) in frame.iter_mut().zip(bytes) {
        *place = *byte;
    }
    frame
}

fn router_answers(card: &mut NetworkCard) -> bool {
    let Some(own) = card.address() else {
        return false;
    };
    if !card.send(&question_about_router(own)) {
        return false;
    }
    let give_up = ticks() + SECONDS_FOR_ROUTER * ticks_per_second();
    let mut room = [0; BUFFER_BYTES];
    loop {
        while let Some(frame) = card.take_received(&mut room) {
            if frame.len() >= QUESTION_BYTES
                && frame[..ADDRESS_BYTES] == own
                && frame[12..14] == [8, 6]
                && frame[21] == ANSWERS
                && frame[28..32] == ROUTER_NUMBER
            {
                return true;
            }
        }
        if receive_until(OWN_REQUESTS, give_up).status != Status::Notified {
            return false;
        }
    }
}

fn check_network(checks: &mut Checks) {
    let mut card = NetworkCard::new(NETWORK);
    checks.record(
        "the router answers through the network card, again and again",
        (0..ROUNDS_WITH_ROUTER).all(|_| router_answers(&mut card)),
    );
    let too_long = [0; LONGEST as usize + 1];
    checks.record(
        "the network card sends only whole packets from its own buffers",
        !card.send(&too_long)
            && !card.send(&too_long[..13])
            && call(NETWORK, Message([2, u64::from(BUFFERS), 60, 0]))
                .message
                .0[0]
                == 0
            && call(NETWORK, Message([2, u64::MAX, 60, 0])).message.0[0] == 0
            && card.send(&too_long[..usize::from(LONGEST)])
            && router_answers(&mut card),
    );
    checks.record(
        "a restarted network driver starts afresh",
        stop(NETWORK_SUPERVISION) == Status::Completed
            && card.address().is_none()
            && restart(NETWORK_SUPERVISION, 0) == Status::Completed
            && router_answers(&mut card),
    );
}

fn check_real_time(checks: &mut Checks) {
    let unix_before = unix_time_ns();
    let wait = ticks_per_second() / 50;
    let end = ticks() + wait;
    while ticks() < end {
        receive_until(OWN_REQUESTS, end);
    }
    let advanced = unix_time_ns().checked_sub(unix_before);
    checks.record(
        "the date and time move on while a process sleeps",
        advanced.is_some_and(|advanced| advanced >= ticks_to_ns(wait)),
    );
    let _ = writeln!(
        checks.console,
        "  unix seconds {}",
        unix_before / 1_000_000_000
    );
}

fn check_randomness(checks: &mut Checks) {
    let samples = [random_words(), random_words()];
    checks.record(
        "every request for random numbers gets new ones",
        samples[0].is_some() && samples[1].is_some() && samples[0] != samples[1],
    );
    if let Some([word, ..]) = samples[0] {
        let _ = writeln!(checks.console, "  random sample {word:016x}");
    }
}

fn report_delivery(checks: &mut Checks) {
    let length = unsafe { (DELIVERED_LENGTH as *const usize).read_volatile() };
    let digest = (0..length).fold(0, |digest, offset| {
        let byte = unsafe { (DELIVERED as *const u8).add(offset).read_volatile() };
        (digest * 31 + u32::from(byte)) % 65521
    });
    let _ = writeln!(
        checks.console,
        "  delivered {length} bytes, digest {digest}"
    );
}

fn check_touch(checks: &mut Checks) {
    let service = TouchService(TOUCH);
    if !service.is_present() {
        return;
    }
    let _ = writeln!(checks.console, "  waiting for a touch");
    let mut seen = [None; EXPECTED_TOUCHES.len()];
    let mut count = 0;
    let give_up = ticks() + TOUCH_SECONDS * ticks_per_second();
    while count < seen.len() {
        if let Ok(Some(timed)) = service.next_touch() {
            let moves_on = count > 0
                && timed.touch.phase == Phase::Move
                && seen[count - 1].is_some_and(|last: Touch| {
                    last.phase == Phase::Move && last.finger == timed.touch.finger
                });
            count += usize::from(!moves_on);
            seen[count - 1] = Some(timed.touch);
        } else if receive_until(OWN_REQUESTS, give_up).status != Status::Notified {
            break;
        }
    }
    let expected = seen == EXPECTED_TOUCHES.map(Some);
    if !expected {
        let _ = writeln!(checks.console, "  saw {seen:?}");
    }
    checks.record("two fingers on the screen reach the app", expected);
    check_button(checks);
}

fn check_sound(checks: &mut Checks) {
    let speaker = SpeakerService(SPEAKER);
    let wait = |milliseconds: u64| {
        let end = ticks() + milliseconds * ticks_per_second() / 1000;
        receive_until(OWN_REQUESTS, end);
    };
    let was_silent = !speaker.is_playing();
    let has_started = speaker.play(Tone::Alarm) == Some(true);
    for _ in 0..LOOKS_AT_ALARM {
        wait(MILLISECONDS_BETWEEN_LOOKS);
    }
    let goes_on = speaker.is_playing();
    speaker.silence();
    checks.record(
        "an alarm sounds until it is silenced",
        was_silent && has_started && goes_on && !speaker.is_playing(),
    );
    let has_started = speaker.play(Tone::Message) == Some(true);
    let give_up = ticks() + SECONDS_OF_MESSAGE * ticks_per_second();
    while speaker.is_playing() && ticks() < give_up {
        wait(MILLISECONDS_BETWEEN_LOOKS);
    }
    checks.record(
        "a short sound plays and ends by itself",
        has_started && !speaker.is_playing(),
    );
}

fn check_button(checks: &mut Checks) {
    let button = ButtonService(BUTTON);
    let was_quiet = button.take_presses().unwrap_or(0) == 0;
    let _ = writeln!(checks.console, "  waiting for the button");
    let give_up = ticks() + TOUCH_SECONDS * ticks_per_second();
    let mut all_arrived = true;
    for _ in 0..EXPECTED_PRESSES {
        let mut presses = 0;
        while presses == 0 && receive_until(OWN_REQUESTS, give_up).status == Status::Notified {
            presses = button.take_presses().unwrap_or(0);
        }
        all_arrived &= presses == 1;
        let _ = writeln!(checks.console, "  button pressed");
    }
    checks.record(
        "each press of the button arrives once",
        was_quiet && all_arrived && button.take_presses().unwrap_or(0) == 0,
    );
}

fn check_shared_memory_is_intact(checks: &mut Checks) {
    checks.record(
        "attackers that could only read shared memory left it unchanged",
        shared_memory_is_intact(),
    );
}

fn shared_memory_is_intact() -> bool {
    let words = SHARED_VIEW_BYTES / 8;
    [0, 1, words / 2, words - 1].into_iter().all(|word| {
        let request = Message([READ_SHARED_WORD, word as u64 * 8, 0, 0]);
        call(ECHO, request).message.0[0] == SECRET + word as u64
    })
}

fn check_restart(checks: &mut Checks) {
    let attack = Attack::DirtyMemoryThenCrash as u64;
    let service = Slot(FIRST_ATTACKER + attack);
    let supervised = Slot(FIRST_SUPERVISED + attack);
    let order = Message([CHECK_SCRATCH_IS_EMPTY, 0, 0, 0]);
    checks.record(
        "only a supervisor can restart a process",
        restart(service, 0) == Status::Denied,
    );
    checks.record(
        "a crashed service is unreachable",
        call(service, order).status == Status::PeerStopped,
    );
    checks.record(
        "a supervisor can restart it",
        wait_for_stop(supervised) == Status::Completed
            && restart(supervised, attack) == Status::Completed,
    );
    checks.record(
        "a running process cannot be restarted",
        restart(supervised, attack) == Status::NotStopped,
    );
    checks.record(
        "the restarted service answers, without its old memory",
        call(service, order).message.0[0] == 1,
    );
    let again = Slot(FIRST_SUPERVISED + Attack::ReadKernelCode as u64);
    let crashing = Slot(FIRST_ATTACKER + Attack::ReadKernelCode as u64);
    let restarted = restart(again, Attack::ReadKernelCode as u64) == Status::Completed
        && call(crashing, Message::default()).status == Status::Completed;
    checks.record(
        "a waiting supervisor is woken when a service crashes",
        restarted
            && wait_for_stop(again) == Status::Completed
            && restart(again, Attack::ReadKernelCode as u64) == Status::Completed,
    );
}

fn freezes_and_goes_on() -> bool {
    let spins = || {
        let_others_run();
        unsafe { (COUNT_OF_SPINS as *const u64).read_volatile() }
    };
    let before = spins();
    let is_refused = freeze(SPARE) == Status::Denied && thaw(SPARE) == Status::Denied;
    let goes_on_after_refusal = spins() > before;
    let is_frozen = freeze(SPARE_SUPERVISION) == Status::Completed;
    let frozen_at = spins();
    let stays_frozen = spins() == frozen_at && !is_stopped(SPARE_SUPERVISION);
    let is_thawed = thaw(SPARE_SUPERVISION) == Status::Completed;
    let goes_on = spins() > frozen_at;
    let is_frozen_again = freeze(SPARE_SUPERVISION) == Status::Completed;
    before > 0
        && is_refused
        && goes_on_after_refusal
        && is_frozen
        && frozen_at > before
        && stays_frozen
        && is_thawed
        && goes_on
        && is_frozen_again
}

fn let_others_run() -> bool {
    let long_enough = ticks() + ticks_per_second() / 50;
    wait_for_notice(OWN_REQUESTS, long_enough) == Status::DeadlinePassed
}

fn wait_until_time_allowance_is_new() {
    receive_until(OWN_REQUESTS, ticks() + ticks_per_second() / 5);
}

fn check_deadline(checks: &mut Checks, name: &str, metric: &str) {
    let wait = ticks_per_second() / 50;
    wait_until_time_allowance_is_new();
    let mut lateness = [0; DEADLINES];
    let never_early = lateness.iter_mut().all(|late| {
        let deadline = ticks() + wait;
        let status = receive_until(OWN_REQUESTS, deadline).status;
        let passed = ticks().checked_sub(deadline);
        *late = ticks_to_ns(passed.unwrap_or(0));
        status == Status::DeadlinePassed && passed.is_some()
    });
    let already_passed = receive_until(OWN_REQUESTS, ticks()).status;
    checks.record(
        name,
        never_early && already_passed == Status::DeadlinePassed,
    );
    lateness.sort_unstable();
    let _ = writeln!(
        checks.console,
        "METRIC {metric}_ns median={} min={} max={} samples={DEADLINES}",
        lateness[DEADLINES / 2],
        lateness[0],
        lateness[DEADLINES - 1],
    );
}

fn measure_round_trip(checks: &mut Checks) {
    let mut samples = [0_u64; SAMPLES];
    for sample in &mut samples {
        let start = ticks();
        for _ in 0..ROUND_TRIPS_PER_SAMPLE {
            call(ECHO, Message::default());
        }
        *sample = ticks_to_ns(ticks() - start) / ROUND_TRIPS_PER_SAMPLE;
    }
    samples.sort_unstable();
    let _ = writeln!(
        checks.console,
        "METRIC message_round_trip_ns median={} p99={} max={} samples={SAMPLES}",
        samples[SAMPLES / 2 - 1],
        samples[SAMPLES * 99 / 100 - 1],
        samples[SAMPLES - 1],
    );
}

fn check_attacks(checks: &mut Checks) {
    let secret = SECRET_PAGE as *mut u64;
    let mapped = map_memory(SECRET_PAGE) == Status::Completed;
    checks.record("a process can ask for its own memory", mapped);
    if mapped {
        unsafe { secret.write_volatile(SECRET) };
    }
    checks.record(
        "a new process starts with empty registers",
        thread_pointer() == 0,
    );
    set_thread_pointer(SECRET);
    for attack in Attack::ALL {
        let attacker = Slot(FIRST_ATTACKER + attack as u64);
        let started = call(attacker, Message::default()).status == Status::Completed;
        let contained = match attack {
            Attack::NeverYield => let_others_run() && let_others_run(),
            Attack::KeepEveryoneWaiting => {
                let least_urgent_still_answers = (0..50).all(|_| {
                    let_others_run() && call(ECHO, Message::default()).status == Status::Completed
                });
                stop(Slot(FIRST_SUPERVISED + attack as u64));
                least_urgent_still_answers
            }
            _ => call(attacker, Message::default()).status == Status::PeerStopped,
        };
        checks.record(
            format_args!("attack contained: {attack:?}"),
            started && contained,
        );
    }
    checks.record(
        "registers survive interruption by another process",
        registers_survive_interruption(),
    );
    checks.record(
        "the attacked process kept its private register",
        thread_pointer() == SECRET,
    );
    if mapped {
        let intact = unsafe { secret.read_volatile() } == SECRET;
        checks.record("the attacked process kept its secret", intact);
    }
}

fn check_reused_memory_is_empty(checks: &mut Checks) {
    let pages = 8;
    let empty = (0..pages).all(|page| {
        let address = SCRATCH_PAGES + page * PAGE_SIZE;
        map_memory(address) == Status::Completed
            && (0..PAGE_SIZE / 8)
                .all(|word| unsafe { (address as *const u64).add(word).read_volatile() } == 0)
    });
    checks.record("memory from a stopped process arrives empty", empty);
}

fn check_mapping_many_pages(checks: &mut Checks) {
    let start = SCRATCH_PAGES + 32 * PAGE_SIZE;
    let usable = map_pages(start, 16) == (Status::Completed, 16)
        && (0..16).all(|page| {
            let word = (start + page * PAGE_SIZE) as *mut u64;
            unsafe { word.write_volatile(SECRET) };
            unsafe { word.read_volatile() == SECRET }
        });
    checks.record("a process can map many pages at once", usable);
    checks.record(
        "a request for too many pages is refused",
        map_pages(SCRATCH_PAGES + 256 * PAGE_SIZE, u64::MAX) == (Status::TooManyPages, 0),
    );
}

fn check_giving_memory_back(checks: &mut Checks) {
    let start = SCRATCH_PAGES + 128 * PAGE_SIZE;
    let whole_range = |word: u64| {
        map_pages(start, 64) == (Status::Completed, 64)
            && (0..64).all(|page| {
                let first = (start + page * PAGE_SIZE) as *mut u64;
                let was_empty = unsafe { first.read_volatile() } == 0;
                unsafe { first.write_volatile(word) };
                was_empty
            })
    };
    let all_return = (0..1000).all(|round| {
        whole_range(round + 1) && give_pages_back(start, 64) == (Status::Completed, 64)
    });
    checks.record(
        "memory that is given back can be used again and arrives empty",
        all_return,
    );
    let middle = start + PAGE_SIZE;
    let has_hole = map_pages(start, 3) == (Status::Completed, 3)
        && give_pages_back(middle, 1) == (Status::Completed, 1)
        && give_pages_back(start, 3) == (Status::BadAddress, 1)
        && give_pages_back(middle + PAGE_SIZE, 1) == (Status::Completed, 1);
    checks.record("a page can be given back only once", has_hole);
    checks.record(
        "code and shared memory can't be given back",
        [0x40_0000, SHARED_VIEW].map(|address| give_pages_back(address, 1))
            == [(Status::Denied, 0); 2],
    );
}

fn check_quota(checks: &mut Checks) {
    let first_unused = SCRATCH_PAGES + 64 * PAGE_SIZE;
    let refusal = (0..10_000)
        .map(|page| map_memory(first_unused + page * PAGE_SIZE))
        .find(|status| *status != Status::Completed);
    checks.record(
        "a process cannot take more memory than its quota",
        refusal == Some(Status::QuotaReached),
    );
}
