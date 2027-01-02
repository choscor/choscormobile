use crate::Connections;

const NO_PASS: u64 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Allowed { pass: u64 },
    Refused,
    Undecided,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Access<const PLACES: usize> {
    connections: Option<Connections>,
    apps: [Option<u32>; PLACES],
    passes: [u64; PLACES],
}

impl<const PLACES: usize> Access<PLACES> {
    pub const LOCKED: Self = Self {
        connections: None,
        apps: [None; PLACES],
        passes: [NO_PASS; PLACES],
    };

    #[must_use]
    pub const fn connections(&self) -> Option<&Connections> {
        self.connections.as_ref()
    }

    #[must_use]
    pub const fn passes(&self) -> [u64; PLACES] {
        self.passes
    }

    pub fn unlock(&mut self, connections: Connections) {
        self.lock();
        self.connections = Some(connections);
    }

    pub fn lock(&mut self) {
        *self = Self::LOCKED;
    }

    pub fn start(&mut self, place: usize, app: u32) {
        self.leave(place);
        if let Some(running) = self.apps.get_mut(place) {
            *running = Some(app);
        }
    }

    pub fn leave(&mut self, place: usize) {
        if let (Some(app), Some(pass)) = (self.apps.get_mut(place), self.passes.get_mut(place)) {
            *app = None;
            *pass = NO_PASS;
        }
    }

    pub fn ask(&mut self, place: usize, fresh: [u64; 4]) -> Option<Permission> {
        let app = (*self.apps.get(place)?)?;
        match self.connections.as_ref()?.may_connect(app) {
            None => Some(Permission::Undecided),
            Some(false) => Some(Permission::Refused),
            Some(true) => {
                let pass = fresh.into_iter().find(|word| *word != NO_PASS)?;
                *self.passes.get_mut(place)? = pass;
                Some(Permission::Allowed { pass })
            }
        }
    }

    pub fn decide(&mut self, app: u32, is_allowed: bool) -> bool {
        if !is_allowed {
            self.end(app);
        }
        let connections = self.connections.as_mut();
        connections.is_some_and(|known| known.decide(app, is_allowed))
    }

    pub fn forget(&mut self, app: u32) -> bool {
        self.end(app);
        let connections = self.connections.as_mut();
        connections.is_some_and(|known| known.forget(app))
    }

    fn end(&mut self, app: u32) {
        for (running, pass) in self.apps.iter().zip(&mut self.passes) {
            if *running == Some(app) {
                *pass = NO_PASS;
            }
        }
    }
}
