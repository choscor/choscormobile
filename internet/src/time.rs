pub type Milliseconds = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment(pub Milliseconds);

impl Moment {
    #[must_use]
    pub const fn after(self, wait: Milliseconds) -> Self {
        Self(self.0.saturating_add(wait))
    }

    #[must_use]
    pub const fn since(self, earlier: Self) -> Milliseconds {
        self.0.saturating_sub(earlier.0)
    }
}

#[must_use]
pub fn earliest(moments: impl IntoIterator<Item = Option<Moment>>) -> Option<Moment> {
    moments.into_iter().flatten().min()
}
