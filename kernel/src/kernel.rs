use crate::board::{self, FRAME_POOL_FRAMES, Interrupt, Serial};
#[cfg(feature = "census")]
use crate::census::Census;
use crate::manifest::{
    BUTTON_ENDPOINT, DISK_ENDPOINT, Driven, MANIFEST, PROCESSES, Region, SCREEN_PIXELS,
    SHARED_REGIONS, SPEAKER_ENDPOINT, TOUCH_ENDPOINT, URGENCIES,
};
use crate::memory::{PhysicalMemory, clear_page, constant_page, fill_frame, frame_page};
use crate::processor;
use crate::programs::{PROGRAMS, Segment};
use crate::screen;
use crate::touch;
use crate::vectors::VectorRegisters;
use crate::{delivery, disk, sound};
use choscormobile_kcore::abi::KernelCall;
use choscormobile_kcore::budgets::{Budgets, Limits};
use choscormobile_kcore::capability::{Badge, Capability, EndpointId, ProcessId};
use choscormobile_kcore::frames::{FrameError, FramePool};
use choscormobile_kcore::paging::{
    MapError, PAGE_BYTES, PAGE_SIZE, PhysicalPage, UserAccess, UserPage, map_user,
};
use choscormobile_kcore::random::Generator;
use choscormobile_kcore::system::{Activity, Delivery, Message, Status, System};
use choscormobile_kcore::waits::{NEVER, Waits};
use core::fmt::{self, Write as _};
use core::mem::size_of;

const ENDPOINTS: usize = PROCESSES;
const SLOTS: usize = 64;
const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;
const MILLISECONDS_PER_PERIOD: u64 = 100;
const MOST_PAGES_PER_CALL: u64 = 64;
const USER_STACK_TOP: u64 = 0x7000_0000;
const EXCEPTION_CLASS_SHIFT: u32 = 26;
const CLASS_KERNEL_CALL: u64 = 0x15;
const CLASS_INSTRUCTION_ACCESS: u64 = 0x20;
const CLASS_DATA_ACCESS: u64 = 0x24;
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
    _padding: u64,
}

const _: () = assert!(size_of::<Context>() == 288);

impl Context {
    const EMPTY: Self = Self {
        registers: [0; 31],
        stack_pointer: 0,
        program_counter: 0,
        processor_state: 0,
        thread_pointer: 0,
        _padding: 0,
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

pub type Rights = System<PROCESSES, ENDPOINTS, SLOTS>;

pub struct Kernel {
    system: Rights,
    frames: &'static mut Frames,
    contexts: [Context; PROCESSES],
    vectors: [VectorRegisters; PROCESSES],
    user_roots: [Option<PhysicalPage>; PROCESSES],
    empty_user_root: Option<PhysicalPage>,
    current: ProcessId,
    slice_end: u64,
    budgets: Budgets<PROCESSES>,
    limits: Limits,
    running_since: u64,
    waits: Waits<PROCESSES, ENDPOINTS>,
    randomness: Generator,
    unix_ns_at_start: u64,
    #[cfg(feature = "census")]
    census: Census,
    #[cfg(feature = "crash")]
    sound_interrupts: u32,
}

impl Kernel {
    pub const fn new(frames: &'static mut Frames) -> Self {
        Self {
            system: System::new(),
            frames,
            contexts: [Context::EMPTY; PROCESSES],
            vectors: [VectorRegisters::EMPTY; PROCESSES],
            user_roots: [None; PROCESSES],
            empty_user_root: None,
            current: ProcessId(0),
            slice_end: 0,
            budgets: Budgets::new(URGENCIES),
            limits: Limits {
                period: 0,
                alone: 0,
                together: 0,
            },
            running_since: 0,
            waits: Waits::nobody(),
            randomness: Generator::WITHOUT_SEED,
            unix_ns_at_start: 0,
            #[cfg(feature = "census")]
            census: Census::NOTHING_COUNTED,
            #[cfg(feature = "crash")]
            sound_interrupts: 0,
        }
    }

    pub const fn set_empty_user_root(&mut self, root: PhysicalPage) {
        self.empty_user_root = Some(root);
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
                self.system.stop(process);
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
            Some(Driven::Speaker) => sound::restart(),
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
        let page = frame_page(self.frames.allocate(process)?);
        clear_page(page);
        Ok(page)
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
        if choscormobile_kcore::paging::lookup(&PhysicalMemory, root, address).is_some() {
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

    pub fn first_context(&mut self) -> Context {
        let mut context = Context::EMPTY;
        let first = self
            .system
            .next_to_run_after(self.current, &self.budgets.urgencies)
            .expect("the manifest starts at least one process");
        self.switch_to(first, &mut context);
        context
    }

    pub fn handle_synchronous(&mut self, context: &mut Context) {
        let cause = processor::exception_cause();
        let address = processor::fault_address();
        let preferred = match cause >> EXCEPTION_CLASS_SHIFT {
            CLASS_KERNEL_CALL => self.handle_call(context),
            CLASS_DATA_ACCESS => self.stop_current(StopReason::DataAccess { address }),
            CLASS_INSTRUCTION_ACCESS => {
                self.stop_current(StopReason::InstructionAccess { address })
            }
            _ => self.stop_current(StopReason::ForbiddenInstruction { cause }),
        };
        self.resume(context, preferred);
    }

    pub fn handle_interrupt(&mut self, context: &mut Context) {
        let mut slice_is_over = false;
        let mut woken = None;
        board::handle_interrupt(|interrupt| match interrupt {
            Interrupt::Timer => slice_is_over = self.handle_timer(),
            other => woken = self.handle_device(other),
        });
        let next = self
            .system
            .next_to_run_after(self.current, &self.budgets.urgencies);
        self.resume(context, woken.or_else(|| next.filter(|_| slice_is_over)));
    }

    fn handle_device(&mut self, interrupt: Interrupt) -> Option<ProcessId> {
        #[cfg(feature = "census")]
        if interrupt == Interrupt::Button {
            self.census.write(&self.system, self.frames);
        }
        let endpoint = match interrupt {
            Interrupt::Button => BUTTON_ENDPOINT,
            Interrupt::Device { slot } if touch::take_interrupt(slot) => TOUCH_ENDPOINT,
            Interrupt::Device { slot } if disk::take_interrupt(slot) => DISK_ENDPOINT,
            Interrupt::Device { slot } if sound::take_interrupt(slot) => SPEAKER_ENDPOINT,
            Interrupt::Device { .. } | Interrupt::Timer | Interrupt::Unexpected => return None,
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
        self.wake_receivers_past_their_deadline();
        self.charge_current();
        let slice_is_over = processor::clock_ticks() >= self.slice_end;
        if slice_is_over {
            self.slice_end = processor::end_of_time_slice();
        }
        self.set_timer(self.slice_end);
        slice_is_over
    }

    fn wake_receivers_past_their_deadline(&mut self) {
        let now = processor::clock_ticks();
        while let Some(process) = self.waits.past_deadline(now) {
            self.waits.stop_waiting(process);
            self.wake(process, Status::DeadlinePassed);
        }
    }

    const fn wake(&mut self, process: ProcessId, reason: Status) {
        self.system.stop_receiving(process, reason);
        self.system.resume(process, reason);
    }

    const fn notify(&mut self, endpoint: EndpointId) -> Option<ProcessId> {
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
        self.system.pause(process);
        self.waits.wait_for(process, endpoint);
        self.note_deadline(process, deadline);
        None
    }

    fn create_send_right(&mut self, owner: ProcessId, slot: u64, badge: Badge) -> Delivery {
        match self.system.create_send_right(owner, slot, badge) {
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

    fn take_notice(&mut self, server: ProcessId, slot: u64) -> bool {
        match self.system.capability(server, slot) {
            Capability::Receive { endpoint } => self.waits.take_notice(endpoint),
            _ => false,
        }
    }

    fn charge_current(&mut self) {
        let now = processor::clock_ticks();
        let ran_for = now.saturating_sub(self.running_since);
        self.budgets
            .charge(self.current, ran_for, now, self.limits, &URGENCIES);
        self.running_since = now;
    }

    fn set_timer(&self, latest: u64) {
        processor::interrupt_at(latest.min(self.waits.earliest_deadline()));
    }

    fn note_deadline(&mut self, receiver: ProcessId, deadline: u64) {
        let waiting = matches!(
            self.system.processes[receiver.index()].activity,
            Activity::Receiving { .. } | Activity::Paused
        );
        if waiting && deadline != 0 {
            self.waits.wait_until(receiver, deadline);
            self.wake_receivers_past_their_deadline();
            self.set_timer(self.slice_end);
        }
    }

    fn sleep_until_a_process_is_ready(&mut self) -> ProcessId {
        self.charge_current();
        loop {
            processor::interrupt_at(self.waits.earliest_deadline());
            #[cfg(not(feature = "census"))]
            processor::sleep_until_interrupt();
            #[cfg(feature = "census")]
            self.census.sleep(processor::sleep_until_interrupt);
            board::handle_interrupt(|interrupt| {
                self.handle_device(interrupt);
            });
            self.wake_receivers_past_their_deadline();
            if let Some(ready) = self
                .system
                .next_to_run_after(self.current, &self.budgets.urgencies)
            {
                self.running_since = processor::clock_ticks();
                self.slice_end = processor::end_of_time_slice();
                self.set_timer(self.slice_end);
                return ready;
            }
        }
    }

    fn handle_call(&mut self, context: &mut Context) -> Option<ProcessId> {
        let caller = self.current;
        let first = context.registers[0];
        let message = context.message();
        let number = KernelCall::from_number(context.registers[8]);
        if number == Some(KernelCall::Call) && context.attached(number) != 0 {
            context.deliver(Delivery::status_only(Status::Denied));
            return None;
        }
        let Some(parcel) = self.system.pack(caller, message, context.attached(number)) else {
            context.deliver(Delivery::status_only(Status::Denied));
            return None;
        };
        match number {
            Some(KernelCall::Call) => {
                self.system.call(caller, first, parcel);
                match self.system.processes[caller.index()].activity {
                    Activity::AwaitingReply { server } => Some(server),
                    _ => None,
                }
            }
            Some(KernelCall::Receive) => {
                if self.take_notice(caller, first) {
                    context.deliver(Delivery::status_only(Status::Notified));
                    return None;
                }
                self.system.receive(caller, first);
                self.note_deadline(caller, context.deadline());
                None
            }
            Some(KernelCall::Reply) => {
                let status = self.system.reply(caller, parcel);
                context.deliver(Delivery::status_only(status));
                None
            }
            Some(KernelCall::ReplyAndReceive) => {
                let client = self.system.processes[caller.index()].owes_reply_to;
                if self.take_notice(caller, first) {
                    self.system.reply(caller, parcel);
                    context.deliver(Delivery::status_only(Status::Notified));
                    return None;
                }
                self.system.reply_and_receive(caller, first, parcel);
                self.note_deadline(caller, context.deadline());
                client
            }
            Some(KernelCall::Yield) => {
                context.deliver(Delivery::status_only(Status::Completed));
                self.system
                    .next_to_run_after(caller, &self.budgets.urgencies)
            }
            Some(KernelCall::Exit) => self.stop_current(StopReason::Finished),
            Some(KernelCall::WaitForStop) => {
                self.system.wait_for_stop(caller, first);
                None
            }
            Some(KernelCall::WaitForNotice) => {
                if let Some(status) = self.wait_for_notice(caller, first, context.deadline()) {
                    context.deliver(Delivery::status_only(status));
                }
                None
            }
            Some(immediate) => {
                context.deliver(self.answer_at_once(immediate, caller, first, message));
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
        first: u64,
        message: Message,
    ) -> Delivery {
        let status = match call {
            KernelCall::MapMemory => {
                let (status, mapped) = self.map_new_pages(caller, first, message.0[0]);
                return Delivery {
                    message: Message([mapped, 0, 0, 0]),
                    ..Delivery::status_only(status)
                };
            }
            KernelCall::CreateSendRight => {
                return self.create_send_right(caller, first, Badge(message.0[0]));
            }
            KernelCall::UnixTime => return self.unix_time(),
            KernelCall::Random => return self.random_words(),
            KernelCall::PowerOff => {
                if self.system.capability(caller, first) == Capability::PowerOff {
                    finish(message.0[0] == 1);
                }
                Status::Denied
            }
            KernelCall::DropRight => self.system.drop_right(caller, first),
            KernelCall::Restart => self.restart(caller, first, message.0[0]),
            KernelCall::Stop => self.stop_supervised(caller, first),
            KernelCall::IsStopped => match self.system.may_restart(caller, first) {
                Ok(_) => Status::Completed,
                Err(refused) => refused,
            },
            KernelCall::StartDevice => {
                let has_started = match MANIFEST[caller.index()].drives {
                    Some(Driven::Disk) => disk::look_at_requests(),
                    Some(Driven::Speaker) => sound::look_at_requests(),
                    None => false,
                };
                if has_started {
                    Status::Completed
                } else {
                    Status::Denied
                }
            }
            KernelCall::Notify => self.notify_through(caller, first),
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
                    .restart(process, MANIFEST[process.index()].granted);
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

    fn stop_current(&mut self, reason: StopReason) -> Option<ProcessId> {
        self.stop(self.current, reason);
        None
    }

    fn stop(&mut self, stopped: ProcessId, reason: StopReason) {
        let entry = &MANIFEST[stopped.index()];
        let _ = writeln!(
            Serial,
            "  [kernel] stopped {} {}: {reason}",
            entry.name, stopped.0
        );
        let empty_root = self.empty_user_root.expect("the kernel tables exist");
        match entry.drives {
            Some(Driven::Disk) => disk::stop(),
            Some(Driven::Speaker) => sound::stop(),
            None => {}
        }
        processor::forget_user_tables(stopped, empty_root);
        self.user_roots[stopped.index()] = None;
        self.contexts[stopped.index()] = Context::EMPTY;
        self.waits.stop_waiting(stopped);
        self.system.stop(stopped);
        self.frames.release_all(stopped);
        debug_assert!(self.frames.is_consistent());
        if let Some(root) = self.user_roots[self.current.index()] {
            processor::use_user_tables(self.current, root);
        }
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

    fn resume(&mut self, context: &mut Context, preferred: Option<ProcessId>) {
        debug_assert_eq!(self.system.violation(), None);
        debug_assert!(self.stopped_processes_keep_nothing());
        let system = &self.system;
        let urgencies = &self.budgets.urgencies;
        let may_run = |process: &ProcessId| system.may_run(*process, urgencies);
        let next = preferred
            .filter(may_run)
            .or_else(|| Some(self.current).filter(may_run))
            .or_else(|| system.next_to_run_after(self.current, urgencies))
            .unwrap_or_else(|| self.sleep_until_a_process_is_ready());
        if next != self.current {
            self.contexts[self.current.index()] = *context;
            self.switch_to(next, context);
        } else if let Some(delivery) = self.system.take_delivery(next) {
            context.deliver(delivery);
        }
    }

    fn switch_to(&mut self, next: ProcessId, context: &mut Context) {
        self.charge_current();
        let [save, load] = self
            .vectors
            .get_disjoint_mut([self.current.index(), next.index()])
            .expect("a switch is between two processes");
        VectorRegisters::save_and_load(save, load);
        *context = self.contexts[next.index()];
        self.waits.wait_until(next, NEVER);
        if let Some(delivery) = self.system.take_delivery(next) {
            context.deliver(delivery);
        }
        let root = self.user_roots[next.index()].expect("a live process has page tables");
        processor::use_user_tables(next, root);
        self.current = next;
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
