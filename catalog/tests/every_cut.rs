use std::collections::{BTreeMap, BTreeSet, HashSet};

use choscormobile_catalog::{App, Catalog, Shelf, Spot, Stopped};
use choscormobile_package::{MAKER_BYTES, Maker};

const LONGEST: usize = 4;
const MOST_STEPS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    PowerCut,
    Refused,
    DoneButReportedAsFailed,
}

#[derive(Clone, Copy, Debug)]
enum Wish {
    Install(&'static str, u32),
    Remove(&'static str),
}

const WISHES: [Wish; 5] = [
    Wish::Install("Tally", 1),
    Wish::Install("Tally", 2),
    Wish::Install("Tally", 3),
    Wish::Install("Notes", 1),
    Wish::Remove("Tally"),
];
const FAULTS: [Fault; 3] = [
    Fault::PowerCut,
    Fault::Refused,
    Fault::DoneButReportedAsFailed,
];

#[derive(Clone, Default, PartialEq, Eq, Hash)]
struct Disk {
    packages: BTreeMap<(u32, bool), Vec<u8>>,
    data: BTreeMap<u32, &'static str>,
    catalog: Vec<u8>,
}

struct Faulty<'a> {
    disk: &'a mut Disk,
    steps: usize,
    fault: Option<(usize, Fault)>,
}

impl Faulty<'_> {
    fn step(&mut self, work: impl FnOnce(&mut Disk)) -> Result<(), Fault> {
        let step = self.steps;
        self.steps += 1;
        let fault = self
            .fault
            .filter(|(at, fault)| step == *at || step > *at && *fault == Fault::PowerCut);
        if fault.is_none_or(|(_, fault)| fault == Fault::DoneButReportedAsFailed) {
            work(self.disk);
        }
        fault.map_or(Ok(()), |(_, fault)| Err(fault))
    }
}

impl Shelf for Faulty<'_> {
    type Problem = Fault;

    fn save_package(&mut self, app: u32, spot: Spot, package: &[u8]) -> Result<(), Fault> {
        self.step(|disk| {
            disk.packages
                .insert((app, spot == Spot::Second), package.to_vec());
        })
    }

    fn remove_package(&mut self, app: u32, spot: Spot) -> Result<(), Fault> {
        self.step(|disk| {
            disk.packages.remove(&(app, spot == Spot::Second));
        })
    }

    fn remove_data(&mut self, app: u32) -> Result<(), Fault> {
        self.step(|disk| {
            disk.data.remove(&app);
        })
    }

    fn remove_packages(&mut self, app: u32) -> Result<(), Fault> {
        self.step(|disk| disk.packages.retain(|(owner, _), _| *owner != app))
    }

    fn save_catalog(&mut self, catalog: &[u8]) -> Result<(), Fault> {
        self.step(|disk| disk.catalog = catalog.to_vec())
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct World {
    disk: Disk,
    leaving: BTreeSet<u32>,
}

fn app(name: &str, version: u32) -> App {
    App {
        name: name.to_owned(),
        version,
        maker: Some(Maker::from_bytes(&[1; MAKER_BYTES])),
        ..App::default()
    }
}

fn package(app: &App) -> Vec<u8> {
    format!("{} {}", app.name, app.version).into_bytes()
}

fn start(disk: &Disk) -> Catalog {
    if disk.catalog.is_empty() {
        return Catalog::new(Vec::new());
    }
    Catalog::unpack(Vec::new(), &disk.catalog).expect("the list of apps can be read")
}

fn find(catalog: &Catalog, name: &str) -> Option<(u32, u32)> {
    let mut apps = catalog.apps();
    apps.find(|(_, app)| app.name == name)
        .map(|(number, app)| (number, app.version))
}

fn grant(world: &mut World, wish: Wish, fault: Option<(usize, Fault)>) -> (bool, usize) {
    let mut catalog = start(&world.disk);
    let mut shelf = Faulty {
        disk: &mut world.disk,
        steps: 0,
        fault,
    };
    let is_done = match wish {
        Wish::Install(name, version) => {
            let app = app(name, version);
            let package = package(&app);
            let outcome = catalog.install_on(&mut shelf, app, &package);
            !matches!(outcome, Err(Stopped::Unsure(_)))
        }
        Wish::Remove(name) => {
            let number = find(&catalog, name).map_or(0, |(number, _)| number);
            world.leaving.insert(number);
            catalog.remove_from(&mut shelf, number).is_ok()
        }
    };
    let steps = shelf.steps;
    if is_done {
        assert_eq!(
            catalog,
            start(&world.disk),
            "a finished change is on the disk"
        );
    }
    (is_done, steps)
}

fn use_apps(world: &mut World) {
    let catalog = start(&world.disk);
    for (number, app) in catalog.apps() {
        if world.leaving.contains(&number) {
            continue;
        }
        let spot = catalog.spot(number).expect("an installed app has a spot");
        let found = world.disk.packages.get(&(number, spot == Spot::Second));
        assert_eq!(found, Some(&package(app)), "the app on the list is there");
        let name = if app.name == "Tally" {
            "Tally"
        } else {
            "Notes"
        };
        let owner = *world.disk.data.entry(number).or_insert(name);
        assert_eq!(owner, name, "an app finds only its own data");
    }
}

fn check(before: &World, after: &mut World, wish: Wish, is_done: bool) {
    let (old, new) = (start(&before.disk), start(&after.disk));
    for name in ["Tally", "Notes"] {
        let (was, is) = (find(&old, name), find(&new, name));
        match wish {
            Wish::Install(wanted, version) if wanted == name => {
                let wants = was.is_none_or(|(_, before)| version > before);
                let number = was.or(is).map(|(number, _)| number);
                let updated = number.map(|number| (number, version));
                let is_right = is == was || wants && is == updated;
                assert!(is_right, "{wish:?} left {is:?} after {was:?}");
                assert!(!is_done || !wants || is == updated);
                if was.is_none()
                    && let Some((number, _)) = is
                {
                    assert!(
                        !before.disk.data.contains_key(&number),
                        "a new app starts empty"
                    );
                }
            }
            Wish::Remove(wanted) if wanted == name => {
                assert!(is.is_none() || is == was && !is_done);
                if is_done && let Some((number, _)) = was {
                    let mut packages = after.disk.packages.keys();
                    assert!(packages.all(|(owner, _)| *owner != number));
                    assert!(
                        !after.disk.data.contains_key(&number),
                        "nothing stays behind"
                    );
                }
            }
            _ => assert_eq!(is, was, "{wish:?} changed {name}"),
        }
    }
    for (number, _) in old
        .apps()
        .filter(|(number, _)| !after.leaving.contains(number))
    {
        let (had, has) = (before.disk.data.get(&number), after.disk.data.get(&number));
        assert_eq!(had, has, "data stays until its app is removed");
    }
    use_apps(after);
}

#[test]
fn a_cut_or_a_disk_error_at_any_step_leaves_the_old_app_or_the_new_one() {
    let first = World {
        disk: Disk::default(),
        leaving: BTreeSet::new(),
    };
    let mut seen = HashSet::from([first.clone()]);
    let mut newest = vec![first];
    let (mut cuts, mut longest) = (0, 0);
    for _ in 0..LONGEST {
        for world in std::mem::take(&mut newest) {
            for wish in WISHES {
                let faults = (0..MOST_STEPS).flat_map(|step| FAULTS.map(|fault| (step, fault)));
                for fault in faults.map(Some).chain([None]) {
                    let mut after = world.clone();
                    let (is_done, steps) = grant(&mut after, wish, fault);
                    longest = longest.max(steps);
                    cuts += usize::from(!is_done);
                    check(&world, &mut after, wish, is_done);
                    let mut again = after.clone();
                    let (is_done, _) = grant(&mut again, wish, None);
                    assert!(is_done, "a second try finishes");
                    check(&after, &mut again, wish, true);
                    if seen.insert(after.clone()) {
                        newest.push(after);
                    }
                }
            }
        }
    }
    assert_eq!(longest, MOST_STEPS, "every step was cut");
    assert!(cuts > 100 && seen.len() > 100, "{cuts} {}", seen.len());
}
