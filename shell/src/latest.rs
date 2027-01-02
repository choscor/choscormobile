pub const REST_BETWEEN_NEWS: u32 = 1_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Latest {
    news: Option<u32>,
    rests: u32,
}

impl Latest {
    pub const NONE: Self = Self {
        news: None,
        rests: 0,
    };

    pub const fn learn(&mut self, news: u32) {
        self.news = Some(news);
    }

    pub const fn take(&mut self) -> Option<u32> {
        if self.rests > 0 {
            return None;
        }
        let news = self.news.take();
        if news.is_some() {
            self.rests = REST_BETWEEN_NEWS;
        }
        news
    }

    pub const fn advance(&mut self, milliseconds: u32) {
        self.rests = self.rests.saturating_sub(milliseconds);
    }

    #[must_use]
    pub const fn next_change(&self) -> Option<u32> {
        if self.news.is_some() {
            Some(self.rests)
        } else {
            None
        }
    }
}
