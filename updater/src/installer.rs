#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec;
use choscormobile_kcore::system::Status;
use choscormobile_slots::flash::Flash;
use choscormobile_slots::running::Running;
use choscormobile_startup::install::{Install, Problem};
use choscormobile_startup::{MAKER_BYTES, Maker};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot as Right, receive};
use choscormobile_user::layout::{OTHER_MARKS, OTHER_SYSTEM, STORE_WINDOW};
use choscormobile_user::store::{Answer, StoreService, WINDOW_BYTES};
use choscormobile_user::text::Console;
use choscormobile_user::updates::{PIECE, Progress, Wish, claim_update_store, tell_progress};
use core::fmt::Write as _;

static TRUSTED_MAKER: &[u8; MAKER_BYTES] = include_bytes!(concat!(env!("OUT_DIR"), "/maker"));

const WAKES: Right = Right(0);
const CONSOLE: Right = Right(1);
const KEEPER: Right = Right(2);

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

enum Trouble {
    Store(Answer),
    System(Problem),
}

fn main(running: u64) {
    let Some(running) = Running::from_word(running) else {
        return;
    };
    let Some(right) = claim_update_store(KEEPER) else {
        return;
    };
    let mut store = StoreService::new(right, STORE_WINDOW);
    let [marks, system] = [OTHER_MARKS, OTHER_SYSTEM].map(|start| {
        let mut flash = unsafe { Flash::at(start) };
        flash.make_readable();
        flash
    });
    let maker = Maker::from_bytes(TRUSTED_MAKER);
    let mut install = Some(Install::new(marks, system, maker, running));
    let mut progress = Progress::Ready;
    loop {
        match (tell_progress(KEEPER, progress), install.take()) {
            (Some(Wish::Add), Some(mut begun)) => match add(&mut store, &mut begun) {
                Ok(()) => {
                    install = Some(begun);
                    progress = Progress::Ready;
                }
                Err(trouble) => progress = report(&trouble),
            },
            (Some(Wish::Finish), Some(begun)) => match begun.finish() {
                Ok(claim) => {
                    let version = claim.version;
                    let _ = writeln!(
                        Console(CONSOLE),
                        "version {version} of the system is installed"
                    );
                    progress = Progress::Done;
                }
                Err(problem) => progress = report(&Trouble::System(problem)),
            },
            (_, begun) => {
                install = begun;
                if receive(WAKES).status == Status::Denied {
                    return;
                }
            }
        }
    }
}

fn add(store: &mut StoreService, install: &mut Install<Flash>) -> Result<(), Trouble> {
    let mut part = vec![0; WINDOW_BYTES];
    let mut offset = 0;
    loop {
        let (length, copied) = store
            .read(PIECE, offset, &mut part)
            .map_err(Trouble::Store)?;
        install.add(&part[..copied]).map_err(Trouble::System)?;
        offset += copied as u64;
        if offset >= length {
            return store.remove(PIECE).map_err(Trouble::Store);
        }
        if copied == 0 {
            return Err(Trouble::Store(Answer::Damaged));
        }
    }
}

fn report(trouble: &Trouble) -> Progress {
    let mut console = Console(CONSOLE);
    let (progress, _) = match trouble {
        Trouble::Store(problem) => (
            Progress::Failed,
            writeln!(console, "an update could not be read: {problem:?}"),
        ),
        Trouble::System(Problem::BadChip) => (
            Progress::Failed,
            writeln!(console, "the flash memory did not take an update"),
        ),
        Trouble::System(problem) => (
            Progress::Refused,
            writeln!(console, "an update was refused: {problem:?}"),
        ),
    };
    progress
}
