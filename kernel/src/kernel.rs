use crate::board::{self, FRAME_POOL_FRAMES, KERNEL_HAS_OWN_TABLES, Serial};
#[cfg(feature = "census")]
use crate::census::Census;
use crate::interrupts::{self, Interrupt};
use crate::lock::{self, MOST_CORES};
use crate::log::Log;
use crate::manifest::{
    BUTTON_ENDPOINT, CONSOLE_PROCESS, DISK_ENDPOINT, Driven, MANIFEST, NETWORK_ENDPOINT, PROCESSES,
    Region, SCREEN_PIXELS, SHARED_REGIONS, SPEAKER_ENDPOINT, TOUCH_ENDPOINT, URGENCIES,
};
use crate::memory::{
    PhysicalMemory, clear_page, constant_page, empty_user_root, fill_frame, frame_at, frame_page,
    is_outside_kernel, table_outside,
};
use crate::processor::{
    self, CLASS_DATA_ACCESS, CLASS_INSTRUCTION_ACCESS, CLASS_KERNEL_CALL, EXCEPTION_CLASS_SHIFT,
};
use crate::programs::{PROGRAMS, Segment};
use crate::screen;
use crate::touch;
use crate::vectors::VectorRegisters;
use crate::{delivery, disk, netcard, sound};
use choscormobile_kcore::abi::KernelCall;
use choscormobile_kcore::budgets::{Budgets, Limits};
use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::cores::Cores;
use choscormobile_kcore::frames::{FrameError, FramePool};
use choscormobile_kcore::guarded::Guarded;
use choscormobile_kcore::paging::{
    self, MapError, PAGE_BYTES, PAGE_SIZE, PhysicalPage, UserAccess, UserPage, map_user, unmap_user,
};
use choscormobile_kcore::random::Generator;
use choscormobile_kcore::system::{Activity, Delivery, Message, Status};
use choscormobile_kcore::waits::{NEVER, Turn, Waits};
use core::fmt::{self, Write as _};
use core::mem::size_of;

const ENDPOINTS: usize = PROCESSES;
const SLOTS: usize = 64;
const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;
const MILLISECONDS_PER_PERIOD: u64 = 100;
const MOST_PAGES_PER_CALL: u64 = 64;
const USER_STACK_TOP: u64 = 0x7000_0000;
#[cfg(feature = "crash")]
const SOUND_INTERRUPTS_BEFORE_CRASH: u32 = 6;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Context {
    registers: [u64; 31],
    stack_pointer: u64,
    program_counter: u64,
    processor_state: u64,
    thread_pointer: u64,
    tables_outside: u64,
}

const _: () = assert!(size_of::<Context>() == 288);

impl Context {
    pub const EMPTY: Self = Self {
        registers: [0; 31],
        stack_pointer: 0,
        program_counter: 0,
        processor_state: 0,
        thread_pointer: 0,
        tables_outside: 0,
    };

    const fn message(&self) -> Message {
        Message([
            self.registers[1],
            self.registers[2],
            self.registers[3],
            self.registers[4],
        ])
    }

    const fn attached(&self, call: Option<KernelCall>) -> u64 {
        match call {
            Some(KernelCall::Call | KernelCall::Reply | KernelCall::ReplyAndReceive) => {
                self.registers[5]
            }
            _ => 0,
        }
    }

    const fn deadline(&self) -> u64 {
        self.registers[6]
    }

    fn deliver(&mut self, delivery: Delivery) {
        self.registers[0] = delivery.status as u64;
        self.registers[1] = delivery.badge.0;
        self.registers[2..6].copy_from_slice(&delivery.message.0);
        self.registers[6] = delivery.right.to_number();
    }
}

#[derive(Clone, Copy)]
enum StopReason {
    Finished,
    Ordered,
    DataAccess { address: u64 },
    InstructionAccess { address: u64 },
    ForbiddenInstruction { cause: u64 },
}

impl fmt::Display for StopReason {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Finished => write!(out, "finished"),
            Self::Ordered => write!(out, "by its supervisor"),
            Self::DataAccess { address } => write!(out, "data access at {address:#x}"),
            Self::InstructionAccess { address } => write!(out, "code access at {address:#x}"),
            Self::ForbiddenInstruction { cause } => {
                write!(out, "forbidden instruction, cause {cause:#x}")
            }
        }
    }
}

pub type Frames = FramePool<FRAME_POOL_FRAMES, PROCESSES>;

pub type Rights = Guarded<PROCESSES, ENDPOINTS, SLOTS>;
const _: () = assert!(PROCESSES <= 256 && ENDPOINTS <= 256 && SLOTS <= 256);
const RIGHT_MOMENT: &str = "the kernel changes a process only when the rules allow it";

pub struct Kernel {
    system: Rights,
    frames: &'static mut Frames,
    contexts: [Context; PROCESSES],
    vectors: [VectorRegisters; PROCESSES],
    user_roots: [Option<PhysicalPage>; PROCESSES],
    log: Log,
    cores: Cores<MOST_CORES, PROCESSES>,
    slow_cores: [bool; MOST_CORES],
    core: usize,
    current: ProcessId,
    is_loaded: bool,
    has_user_tables: bool,
    latest: [ProcessId; MOST_CORES],
    slice_ends: [u64; MOST_CORES],
    budgets: Budgets<PROCESSES>,
    limits: Limits,
    running_since: [u64; MOST_CORES],
    waits: Waits<PROCESSES, ENDPOINTS>,
    randomness: Generator,
    unix_ns_at_start: u64,
    #[cfg(feature = "census")]
    census: Census,
    #[cfg(feature = "crash")]
    sound_interrupts: u32,
}

fn listen_again(endpoint: EndpointId) {
    match endpoint {
        TOUCH_ENDPOINT => touch::listen_again(),
        DISK_ENDPOINT => disk::listen_again(),
        NETWORK_ENDPOINT => netcard::listen_again(),
        SPEAKER_ENDPOINT => sound::listen_again(),
        _ => {}
    }
}

impl Kernel {
    pub const fn new(frames: &'static mut Frames) -> Self {
        Self {
            system: Rights::new(),
            frames,
            contexts: [Context::EMPTY; PROCESSES],
            vectors: [VectorRegisters::EMPTY; PROCESSES],
            user_roots: [None; PROCESSES],
            log: Log::EMPTY,
            cores: Cores::none_started(),
            slow_cores: [false; MOST_CORES],
            core: 0,
            current: ProcessId(0),
            is_loaded: false,
            has_user_tables: false,
            latest: [ProcessId(0); MOST_CORES],
            slice_ends: [0; MOST_CORES],
            budgets: Budgets::new(URGENCIES),
            limits: Limits {
                period: 0,
                alone: 0,
                together: 0,
            },
            running_since: [0; MOST_CORES],
            waits: Waits::nobody(),
            randomness: Generator::WITHOUT_SEED,
            unix_ns_at_start: 0,
            #[cfg(feature = "census")]
            census: Census::NOTHING_COUNTED,
            #[cfg(feature = "crash")]
            sound_interrupts: 0,
        }
    }

    pub const fn enter(&mut self, core: usize, waited: Option<u64>) {
        self.core = core;
        self.current = self.latest[core];
        self.is_loaded = self.cores.take(core).is_some();
        self.has_user_tables = waited.is_none();
        if let Some(ticks) = waited {
            self.running_since[core] += ticks;
        }
    }

    pub const fn set_slow_cores(&mut self, slow_cores: [bool; MOST_CORES]) {
        self.slow_cores = slow_cores;
    }

    pub fn start_core(&mut self) {
        self.cores.start(self.core, self.slow_cores[self.core]);
        if self.core != 0 {
            self.limits.together += self.limits.period;
        }
    }

    pub const fn set_randomness(&mut self, randomness: Generator) {
        self.randomness = randomness;
    }

    pub fn read_real_time(&mut self) {
        let now = u64::from(board::unix_seconds()) * NANOSECONDS_PER_SECOND;
        let since_start = processor::ticks_to_ns(processor::clock_ticks());
        self.unix_ns_at_start = now.saturating_sub(since_start);
    }

    fn unix_time(&self) -> Delivery {
        let since_start = processor::ticks_to_ns(processor::clock_ticks());
        Delivery {
            message: Message([self.unix_ns_at_start + since_start, 0, 0, 0]),
            ..Delivery::status_only(Status::Completed)
        }
    }

    pub fn start_every_process(&mut self) {
        let period = processor::ticks_in(MILLISECONDS_PER_PERIOD);
        self.limits = Limits {
            period,
            alone: period / 2,
            together: period / 5 * 4,
        };
        let segments = PROGRAMS.iter().flat_map(|program| program.segments);
        for code in segments.filter(|segment| segment.access == UserAccess::Execute) {
            processor::publish_code(code.stored.as_ptr(), code.stored.len());
        }
        for page in SHARED_REGIONS.iter().flat_map(Region::pages) {
            clear_page(page);
        }
        screen::show_pixels_at(SCREEN_PIXELS.first_page());
        delivery::accept();
        for entry in &MANIFEST {
            let process = self
                .system
                .create_process(entry.granted)
                .expect("the manifest fits the kernel's tables");
            self.frames
                .set_quota(process, entry.guaranteed, entry.quota)
                .expect("the memory covers every guarantee");
            if entry.starts_stopped {
                self.system.stop(process).expect(RIGHT_MOMENT);
            } else {
                self.load_program(process, entry.argument);
            }
        }
    }

    fn load_program(&mut self, process: ProcessId, argument: u64) {
        let entry = &MANIFEST[process.index()];
        let root = self
            .new_frame(process)
            .expect("the guarantee covers the program");
        self.user_roots[process.index()] = Some(root);
        for segment in entry.program.segments {
            if segment.is_shared() {
                self.share_segment(process, segment);
            } else {
                self.copy_segment(process, segment);
            }
        }
        self.copy_segment(
            process,
            &Segment {
                address: USER_STACK_TOP - (entry.stack_pages * PAGE_BYTES) as u64,
                size: entry.stack_pages * PAGE_BYTES,
                access: UserAccess::ReadWrite,
                stored: &[],
            },
        );
        if let Some(window) = &entry.device {
            let page = UserPage::new(window.address).expect("the manifest uses user addresses");
            self.map(process, page, window.device, UserAccess::Device)
                .expect("the window is free");
        }
        for view in entry.views {
            if view.is_cleared_on_start {
                view.region.pages().for_each(clear_page);
            }
            for (offset, shared) in (0..).step_by(PAGE_BYTES).zip(view.region.pages()) {
                let page =
                    UserPage::new(view.address + offset).expect("the manifest uses user addresses");
                self.map(process, page, shared, view.access.to_user_access())
                    .expect("the view is free and the guarantee covers its tables");
            }
        }
        match entry.drives {
            Some(Driven::Disk) => disk::restart(),
            Some(Driven::Network) => netcard::restart(),
            Some(Driven::Speaker) => sound::restart(),
            Some(Driven::Touch) => touch::restart(),
            None => {}
        }
        self.vectors[process.index()] = VectorRegisters::EMPTY;
        let context = &mut self.contexts[process.index()];
        *context = Context::EMPTY;
        context.registers[0] = argument;
        context.stack_pointer = USER_STACK_TOP;
        context.program_counter = entry.program.entry;
    }

    fn share_segment(&mut self, process: ProcessId, segment: &Segment) {
        for (offset, contents) in (0..)
            .step_by(PAGE_BYTES)
            .zip(segment.stored.chunks(PAGE_BYTES))
        {
            let page =
                UserPage::new(segment.address + offset).expect("programs use user addresses");
            self.map(process, page, constant_page(contents), segment.access)
                .expect("segments do not overlap and the guarantee covers their tables");
        }
    }

    fn copy_segment(&mut self, process: ProcessId, segment: &Segment) {
        assert_eq!(segment.access, UserAccess::ReadWrite);
        for offset in (0..segment.size).step_by(PAGE_BYTES) {
            let page = UserPage::new(segment.address + offset as u64)
                .expect("programs use user addresses");
            let frame = self
                .new_frame(process)
                .expect("the guarantee covers the program");
            let stored = segment.stored.get(offset..).unwrap_or_default();
            fill_frame(frame, 0, &stored[..stored.len().min(PAGE_BYTES)]);
            self.map(process, page, frame, UserAccess::ReadWrite)
                .expect("segments do not overlap");
        }
    }

    fn new_frame(&mut self, process: ProcessId) -> Result<PhysicalPage, FrameError> {
        let frame = self.frames.allocate(process, &mut PhysicalMemory)?;
        Ok(frame_page(frame))
    }

    fn map(
        &mut self,
        process: ProcessId,
        page: UserPage,
        target: PhysicalPage,
        access: UserAccess,
    ) -> Result<(), MapError<FrameError>> {
        let root = self.user_roots[process.index()].expect("a live process has page tables");
        map_user(&mut PhysicalMemory, root, page, target, access, |_| {
            self.new_frame(process)
        })?;
        processor::publish_page_table_change();
        Ok(())
    }

    fn map_new_pages(&mut self, process: ProcessId, start: u64, pages: u64) -> (Status, u64) {
        if pages > MOST_PAGES_PER_CALL {
            return (Status::TooManyPages, 0);
        }
        for mapped in 0..pages {
            let status = match start.checked_add(mapped * PAGE_SIZE) {
                Some(address) => self.map_new_page(process, address),
                None => Status::BadAddress,
            };
            if status != Status::Completed {
                return (status, mapped);
            }
        }
        (Status::Completed, pages)
    }

    fn map_new_page(&mut self, process: ProcessId, address: u64) -> Status {
        let Some(page) = UserPage::new(address) else {
            return Status::BadAddress;
        };
        let root = self.user_roots[process.index()].expect("a live process has page tables");
        if paging::lookup(&PhysicalMemory, root, address).is_some() {
            return Status::AlreadyMapped;
        }
        let mapped = self
            .new_frame(process)
            .map_err(MapError::NoTable)
            .and_then(|frame| self.map(process, page, frame, UserAccess::ReadWrite));
        match mapped {
            Ok(()) => Status::Completed,
            Err(MapError::AlreadyMapped) => Status::AlreadyMapped,
            Err(MapError::NoTable(FrameError::OutOfMemory)) => Status::OutOfMemory,
            Err(MapError::NoTable(FrameError::QuotaReached | FrameError::UnknownOwner)) => {
                Status::QuotaReached
            }
        }
    }

    fn take_pages_back(&mut self, process: ProcessId, start: u64, pages: u64) -> (Status, u64) {
        if pages > MOST_PAGES_PER_CALL {
            return (Status::TooManyPages, 0);
        }
        let mut taken = 0;
        let mut status = Status::Completed;
        while status == Status::Completed && taken < pages {
            status = match start.checked_add(taken * PAGE_SIZE) {
                Some(address) => self.take_page_back(process, address),
                None => Status::BadAddress,
            };
            taken += u64::from(status == Status::Completed);
        }
        processor::forget_addresses_of(process);
        (status, taken)
    }

    fn take_page_back(&mut self, process: ProcessId, address: u64) -> Status {
        let root = self.user_roots[process.index()].expect("a live process has page tables");
        let Some((page, found)) =
            UserPage::new(address).zip(paging::lookup(&PhysicalMemory, root, address))
        else {
            return Status::BadAddress;
        };
        let frame = frame_at(found.target())
            .filter(|frame| found.anyone_may_write() && self.frames.release(process, *frame));
        if frame.is_none() {
            return Status::Denied;
        }
        unmap_user(&mut PhysicalMemory, root, page);
        Status::Completed
    }

    fn next_to_run(&self, cores: &Cores<MOST_CORES, PROCESSES>) -> Option<ProcessId> {
        self.system
            .next_to_run_after(self.current, &self.budgets.urgencies, cores.taken())
    }

    pub fn handle_synchronous(&mut self, context: &mut Context) -> Option<ProcessId> {
        if !self.is_loaded {
            return None;
        }
        let cause = processor::exception_cause();
        let address = processor::fault_address();
        assert!(
            !KERNEL_HAS_OWN_TABLES
                || !processor::was_only_forbidden(cause)
                || is_outside_kernel(address),
            "the tables of a process show the kernel at {address:#x}"
        );
        match cause >> EXCEPTION_CLASS_SHIFT {
            CLASS_KERNEL_CALL => self.handle_call(context),
            CLASS_DATA_ACCESS => self.stop_current(StopReason::DataAccess { address }),
            CLASS_INSTRUCTION_ACCESS => {
                self.stop_current(StopReason::InstructionAccess { address })
            }
            _ => self.stop_current(StopReason::ForbiddenInstruction { cause }),
        }
    }

    pub fn handle_interrupt(&mut self) -> Option<ProcessId> {
        let mut slice_is_over = false;
        let mut woken = None;
        interrupts::handle(|interrupt| match interrupt {
            Interrupt::Timer => slice_is_over = self.handle_timer(),
            other => woken = self.handle_device(other),
        });
        let next = self.next_to_run(&self.cores);
        woken.or_else(|| next.filter(|_| slice_is_over))
    }

    pub fn handle_interrupt_while_idle(&mut self) {
        #[cfg(feature = "census")]
        self.census.wake(self.core);
        interrupts::handle(|interrupt| {
            self.handle_device(interrupt);
        });
        self.wake_whoever_is_past_a_deadline();
    }

    fn handle_device(&mut self, interrupt: Interrupt) -> Option<ProcessId> {
        #[cfg(feature = "census")]
        if interrupt == Interrupt::Button {
            self.census.write(
                &self.system,
                self.frames,
                self.cores.started(),
                &mut self.log,
            );
        }
        let endpoint = match interrupt {
            Interrupt::Button => BUTTON_ENDPOINT,
            Interrupt::Device { slot } if touch::take_interrupt(slot) => TOUCH_ENDPOINT,
            Interrupt::Device { slot } if disk::take_interrupt(slot) => DISK_ENDPOINT,
            Interrupt::Device { slot } if netcard::take_interrupt(slot) => NETWORK_ENDPOINT,
            Interrupt::Device { slot } if sound::take_interrupt(slot) => SPEAKER_ENDPOINT,
            Interrupt::Device { slot } => {
                interrupts::disable_device(slot);
                return None;
            }
            Interrupt::Timer | Interrupt::AnotherCore | Interrupt::Unexpected => return None,
        };
        #[cfg(feature = "crash")]
        if endpoint == SPEAKER_ENDPOINT {
            self.sound_interrupts += 1;
            if self.sound_interrupts == SOUND_INTERRUPTS_BEFORE_CRASH {
                self.stop(
                    ProcessId::from_index(SPEAKER_ENDPOINT.index()),
                    StopReason::Finished,
                );
                return None;
            }
        }
        self.notify(endpoint)
    }

    fn handle_timer(&mut self) -> bool {
        self.wake_whoever_is_past_a_deadline();
        self.charge_current();
        let slice_is_over = processor::clock_ticks() >= self.slice_ends[self.core];
        if slice_is_over {
            self.slice_ends[self.core] = processor::end_of_time_slice();
        }
        self.set_timer(self.slice_ends[self.core]);
        slice_is_over
    }

    fn wake_whoever_is_past_a_deadline(&mut self) {
        let now = processor::clock_ticks();
        while let Some(process) = self.waits.past_deadline(now) {
            self.waits.stop_waiting(process);
            self.system
                .stop_calling(process, Status::DeadlinePassed)
                .expect(RIGHT_MOMENT);
            self.wake(process, Status::DeadlinePassed);
        }
    }

    fn wake(&mut self, process: ProcessId, reason: Status) {
        self.system
            .stop_receiving(process, reason)
            .expect(RIGHT_MOMENT);
        self.system.resume(process, reason).expect(RIGHT_MOMENT);
    }

    fn notify(&mut self, endpoint: EndpointId) -> Option<ProcessId> {
        let receiver = self.system.endpoints[endpoint.index()].receiver;
        let woken = self.waits.notify(endpoint, receiver);
        if let Some(process) = woken {
            self.wake(process, Status::Notified);
        }
        woken
    }

    fn wait_for_notice(&mut self, process: ProcessId, slot: u64, deadline: u64) -> Option<Status> {
        let Capability::Receive { endpoint } = self.system.capability(process, slot) else {
            return Some(Status::Denied);
        };
        if self.take_notice(process, slot) {
            return Some(Status::Notified);
        }
        self.system.pause(process).expect(RIGHT_MOMENT);
        self.waits.wait_for(process, endpoint);
        self.note_deadline(process, deadline);
        None
    }

    fn create_send_right(&mut self, owner: ProcessId, slot: u64, badge: Badge) -> Delivery {
        match self
            .system
            .create_send_right(owner, slot, badge)
            .expect(RIGHT_MOMENT)
        {
            Ok(right) => Delivery {
                right,
                ..Delivery::status_only(Status::Completed)
            },
            Err(refused) => Delivery::status_only(refused),
        }
    }

    fn random_words(&mut self) -> Delivery {
        match self.randomness.generate() {
            Some(message) => Delivery {
                message,
                ..Delivery::status_only(Status::Completed)
            },
            None => Delivery::status_only(Status::NoRandomness),
        }
    }

    fn notify_through(&mut self, sender: ProcessId, slot: u64) -> Status {
        match self.system.capability(sender, slot) {
            Capability::Send { endpoint, .. } => {
                self.notify(endpoint);
                Status::Completed
            }
            _ => Status::Denied,
        }
    }

    fn hears_notice(&mut self, server: ProcessId, slot: u64) -> bool {
        let Capability::Receive { endpoint } = self.system.capability(server, slot) else {
            return false;
        };
        let has_caller = !self.system.endpoints[endpoint.index()].senders.is_empty();
        let turn = self.waits.whose_turn(endpoint, has_caller);
        if turn == Turn::Nobody {
            listen_again(endpoint);
        }
        turn == Turn::Notice
    }

    fn take_notice(&mut self, server: ProcessId, slot: u64) -> bool {
        match self.system.capability(server, slot) {
            Capability::Receive { endpoint } => {
                let was_there = self.waits.take_notice(endpoint);
                if !was_there {
                    listen_again(endpoint);
                }
                was_there
            }
            _ => false,
        }
    }

    fn charge_current(&mut self) {
        let now = processor::clock_ticks();
        if self.is_loaded {
            let ran_for = now.saturating_sub(self.running_since[self.core]);
            #[cfg(feature = "census")]
            self.census.charge(
                self.current,
                ran_for,
                self.core,
                self.cores.is_slow(self.core),
            );
            self.budgets
                .charge(self.current, ran_for, now, self.limits, &URGENCIES);
        }
        self.running_since[self.core] = now;
    }

    fn set_timer(&mut self, latest: u64) {
        let deadline = self.waits.earliest_deadline();
        processor::interrupt_at(self.cores.plan_alarm(self.core, latest, deadline));
    }

    fn note_deadline(&mut self, waiter: ProcessId, deadline: u64) {
        let waiting = matches!(
            self.system.processes[waiter.index()].activity,
            Activity::Receiving { .. }
                | Activity::Paused
                | Activity::Sending { .. }
                | Activity::AwaitingReply { .. }
        );
        if waiting && deadline != 0 {
            self.waits.wait_until(waiter, deadline);
            self.wake_whoever_is_past_a_deadline();
            self.set_timer(self.slice_ends[self.core]);
        }
    }

    fn handle_call(&mut self, context: &mut Context) -> Option<ProcessId> {
        let caller = self.current;
        let first = context.registers[0];
        let message = context.message();
        let slot = processor::at_most(first, SLOTS as u64);
        let number = KernelCall::from_number(context.registers[8]);
        let attached = processor::at_most(context.attached(number), SLOTS as u64 + 1);
        if number == Some(KernelCall::Call) && attached != 0 {
            context.deliver(Delivery::status_only(Status::Denied));
            return None;
        }
        let Some(parcel) = self.system.pack(caller, message, attached) else {
            context.deliver(Delivery::status_only(Status::Denied));
            return None;
        };
        match number {
            Some(KernelCall::Call) => {
                self.system.call(caller, slot, parcel).expect(RIGHT_MOMENT);
                self.note_deadline(caller, context.deadline());
                match self.system.processes[caller.index()].activity {
                    Activity::AwaitingReply { server } => Some(server),
                    _ => None,
                }
            }
            Some(KernelCall::Receive) => {
                if self.hears_notice(caller, slot) {
                    context.deliver(Delivery::status_only(Status::Notified));
                    return None;
                }
                self.system.receive(caller, slot).expect(RIGHT_MOMENT);
                self.note_deadline(caller, context.deadline());
                None
            }
            Some(KernelCall::Reply) => {
                let status = self.system.reply(caller, parcel).expect(RIGHT_MOMENT);
                context.deliver(Delivery::status_only(status));
                None
            }
            Some(KernelCall::ReplyAndReceive) => {
                let client = self.system.processes[caller.index()].owes_reply_to;
                if self.hears_notice(caller, slot) {
                    self.system.reply(caller, parcel).expect(RIGHT_MOMENT);
                    context.deliver(Delivery::status_only(Status::Notified));
                    return None;
                }
                self.system
                    .reply_and_receive(caller, slot, parcel)
                    .expect(RIGHT_MOMENT);
                self.note_deadline(caller, context.deadline());
                client
            }
            Some(KernelCall::Yield) => {
                context.deliver(Delivery::status_only(Status::Completed));
                self.next_to_run(&self.cores)
            }
            Some(KernelCall::Exit) => self.stop_current(StopReason::Finished),
            Some(KernelCall::WaitForStop) => {
                self.system.wait_for_stop(caller, slot).expect(RIGHT_MOMENT);
                None
            }
            Some(KernelCall::WaitForNotice) => {
                if let Some(status) = self.wait_for_notice(caller, slot, context.deadline()) {
                    context.deliver(Delivery::status_only(status));
                }
                None
            }
            Some(immediate) => {
                context.deliver(self.answer_at_once(immediate, caller, slot, first, message));
                None
            }
            None => {
                context.deliver(Delivery::status_only(Status::UnknownCall));
                None
            }
        }
    }

    fn answer_at_once(
        &mut self,
        call: KernelCall,
        caller: ProcessId,
        slot: u64,
        address: u64,
        message: Message,
    ) -> Delivery {
        let status = match call {
            KernelCall::MapMemory => {
                let (status, mapped) = self.map_new_pages(caller, address, message.0[0]);
                return Delivery {
                    message: Message([mapped, 0, 0, 0]),
                    ..Delivery::status_only(status)
                };
            }
            KernelCall::GiveMemoryBack => {
                let (status, taken) = self.take_pages_back(caller, address, message.0[0]);
                return Delivery {
                    message: Message([taken, 0, 0, 0]),
                    ..Delivery::status_only(status)
                };
            }
            KernelCall::CreateSendRight => {
                return self.create_send_right(caller, slot, Badge(message.0[0]));
            }
            KernelCall::UnixTime => return self.unix_time(),
            KernelCall::Random => return self.random_words(),
            KernelCall::PowerOff => {
                if self.system.capability(caller, slot) == Capability::PowerOff {
                    self.log.print();
                    finish(message.0[0] == 1);
                }
                Status::Denied
            }
            KernelCall::DropRight => self.system.drop_right(caller, slot).expect(RIGHT_MOMENT),
            KernelCall::Restart => self.restart(caller, slot, message.0[0]),
            KernelCall::Stop => self.stop_supervised(caller, slot),
            KernelCall::Freeze | KernelCall::Thaw => {
                self.freeze_supervised(caller, slot, call == KernelCall::Freeze)
            }
            KernelCall::IsStopped => match self.system.may_restart(caller, slot) {
                Ok(_) => Status::Completed,
                Err(refused) => refused,
            },
            KernelCall::StartDevice => {
                let has_started = match MANIFEST[caller.index()].drives {
                    Some(Driven::Disk) => disk::look_at_requests(),
                    Some(Driven::Network) => netcard::look_at_requests(),
                    Some(Driven::Speaker) => sound::look_at_requests(),
                    Some(Driven::Touch) | None => false,
                };
                if has_started {
                    Status::Completed
                } else {
                    Status::Denied
                }
            }
            KernelCall::Notify => self.notify_through(caller, slot),
            KernelCall::Call
            | KernelCall::Receive
            | KernelCall::Reply
            | KernelCall::ReplyAndReceive
            | KernelCall::Yield
            | KernelCall::Exit
            | KernelCall::WaitForStop
            | KernelCall::WaitForNotice => Status::UnknownCall,
        };
        Delivery::status_only(status)
    }

    fn restart(&mut self, supervisor: ProcessId, slot: u64, argument: u64) -> Status {
        match self.system.may_restart(supervisor, slot) {
            Ok(process) => {
                self.system
                    .restart(process, MANIFEST[process.index()].granted)
                    .expect(RIGHT_MOMENT);
                self.load_program(process, argument);
                Status::Completed
            }
            Err(refused) => refused,
        }
    }

    fn stop_supervised(&mut self, supervisor: ProcessId, slot: u64) -> Status {
        let process = match self.system.supervised(supervisor, slot) {
            Ok(process) => process,
            Err(refused) => return refused,
        };
        if self.system.processes[process.index()].is_live() {
            self.stop(process, StopReason::Ordered);
        }
        Status::Completed
    }

    fn freeze_supervised(&mut self, supervisor: ProcessId, slot: u64, is_frozen: bool) -> Status {
        let process = match self.system.supervised(supervisor, slot) {
            Ok(process) => process,
            Err(refused) => return refused,
        };
        if !is_frozen {
            self.cores.thaw(process);
        } else if self.system.processes[process.index()].is_live() {
            self.cores.freeze(process);
            if let Some(core) = self.cores.core_of(process) {
                interrupts::interrupt_core(core);
            }
        }
        Status::Completed
    }

    fn stop_current(&mut self, reason: StopReason) -> Option<ProcessId> {
        self.stop(self.current, reason);
        None
    }

    fn stop(&mut self, stopped: ProcessId, reason: StopReason) {
        let entry = &MANIFEST[stopped.index()];
        let _ = writeln!(
            self.log,
            "  [kernel] stopped {} {}: {reason}",
            entry.name, stopped.0
        );
        if let Some(core) = self.cores.core_of(stopped) {
            interrupts::interrupt_core(core);
            lock::wait_until_parked(core);
            self.cores.take(core);
        }
        self.cores.thaw(stopped);
        self.is_loaded &= stopped != self.current;
        match entry.drives {
            Some(Driven::Disk) => disk::stop(),
            Some(Driven::Network) => netcard::stop(),
            Some(Driven::Speaker) => sound::stop(),
            Some(Driven::Touch) => touch::stop(),
            None => {}
        }
        processor::forget_user_tables(stopped, empty_user_root());
        self.user_roots[stopped.index()] = None;
        self.contexts[stopped.index()] = Context::EMPTY;
        self.waits.stop_waiting(stopped);
        self.system.stop(stopped).expect(RIGHT_MOMENT);
        self.frames.release_all(stopped);
        debug_assert!(self.frames.is_consistent());
        self.has_user_tables = false;
        if let Some(endpoint) = entry.reports_to {
            self.notify(endpoint);
        }
    }

    fn stopped_processes_keep_nothing(&self) -> bool {
        (0..PROCESSES).all(|index| {
            self.system.processes[index].is_live()
                || (self.user_roots[index].is_none()
                    && self.frames.held_by(ProcessId::from_index(index)) == 0
                    && !self.waits.has_wait(ProcessId::from_index(index)))
        })
    }

    fn choose(
        &self,
        preferred: Option<ProcessId>,
        cores: &Cores<MOST_CORES, PROCESSES>,
    ) -> (Option<ProcessId>, bool) {
        let may_run = |process: &ProcessId| {
            let urgencies = &self.budgets.urgencies;
            self.system.may_run(*process, urgencies, cores.taken())
        };
        let current = self.is_loaded.then_some(self.current);
        let goes_on = preferred
            .filter(may_run)
            .or_else(|| current.filter(may_run));
        let next = goes_on.or_else(|| self.next_to_run(cores));
        (next, goes_on.is_none())
    }

    fn hand_over(
        &self,
        preferred: Option<ProcessId>,
        planned: &mut Cores<MOST_CORES, PROCESSES>,
    ) -> Option<ProcessId> {
        loop {
            let (next, is_just_starting) = self.choose(preferred, planned);
            let next = next?;
            let pace = MANIFEST[next.index()].pace;
            let core = planned.core_to_run(self.core, pace, is_just_starting);
            if core == self.core {
                return Some(next);
            }
            planned.put(core, next);
            interrupts::interrupt_core(core);
        }
    }

    pub fn resume(&mut self, context: &mut Context, preferred: Option<ProcessId>) -> bool {
        debug_assert_eq!(self.system.violation(), None);
        debug_assert!(self.stopped_processes_keep_nothing());
        debug_assert!(self.cores.is_consistent());
        self.print_between_lines();
        let mut planned = None;
        let next = if self.cores.are_mixed() {
            self.hand_over(preferred, planned.insert(self.cores.clone()))
        } else {
            self.choose(preferred, &self.cores).0
        };
        let current = self.is_loaded.then_some(self.current);
        let Some(next) = next else {
            self.rest(context);
            return false;
        };
        if Some(next) != current {
            self.switch_to(next, context);
        } else if let Some(delivery) = self.system.take_delivery(next) {
            context.deliver(delivery);
        }
        if !self.has_user_tables {
            let root = self.user_roots[next.index()].expect("a live process has page tables");
            processor::use_user_tables(next, root);
        }
        if KERNEL_HAS_OWN_TABLES {
            context.tables_outside = processor::tables_outside(next, table_outside());
        }
        self.cores.put(self.core, next);
        if let Some(planned) = &mut planned {
            planned.put(self.core, next);
        }
        self.share_work(planned.as_ref().unwrap_or(&self.cores));
        debug_assert!(self.cores.wakes_by(self.waits.earliest_deadline()));
        true
    }

    fn print_between_lines(&mut self) {
        let console = &self.system.processes[CONSOLE_PROCESS];
        if !self.log.is_empty() && !matches!(console.activity, Activity::Ready) {
            self.log.print();
        }
    }

    fn share_work(&self, cores: &Cores<MOST_CORES, PROCESSES>) {
        if !cores.others_started(self.core) {
            return;
        }
        if let Some(waiting) = self.next_to_run(cores)
            && let pace = MANIFEST[waiting.index()].pace
            && let Some(core) = cores.core_for(waiting, pace, &self.budgets.urgencies)
        {
            interrupts::interrupt_core(core);
        }
    }

    fn rest(&mut self, context: &Context) {
        self.charge_current();
        if self.is_loaded {
            self.contexts[self.current.index()] = *context;
            self.vectors[self.current.index()].save();
            self.is_loaded = false;
        }
        processor::leave_user_tables(empty_user_root());
        self.set_timer(NEVER);
        #[cfg(feature = "census")]
        self.census.sleep(self.core);
    }

    fn switch_to(&mut self, next: ProcessId, context: &mut Context) {
        self.charge_current();
        if self.is_loaded {
            self.contexts[self.current.index()] = *context;
            let [save, load] = self
                .vectors
                .get_disjoint_mut([self.current.index(), next.index()])
                .expect("a switch is between two processes");
            VectorRegisters::save_and_load(save, load);
        } else {
            self.vectors[next.index()].load();
            self.slice_ends[self.core] = processor::end_of_time_slice();
        }
        *context = self.contexts[next.index()];
        self.waits.wait_until(next, NEVER);
        if let Some(delivery) = self.system.take_delivery(next) {
            context.deliver(delivery);
        }
        if !self.is_loaded {
            self.set_timer(self.slice_ends[self.core]);
        }
        self.current = next;
        self.latest[self.core] = next;
        self.is_loaded = true;
        self.has_user_tables = false;
    }
}

fn finish(every_check_passed: bool) -> ! {
    let verdict = if every_check_passed {
        "BOOT OK"
    } else {
        "CHECKS FAILED"
    };
    let _ = writeln!(Serial, "{verdict}");
    board::power_off()
}
