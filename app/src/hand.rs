use choscormobile_ui::{Point, Touch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Debug, Default)]
pub struct Hand {
    first: Option<u8>,
    second: Option<u8>,
}

impl Hand {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            first: None,
            second: None,
        }
    }

    pub fn feel(&mut self, finger: u8, contact: Contact, at: Point) -> Option<Touch> {
        let is_first = self.first == Some(finger);
        let is_second = self.second == Some(finger);
        match contact {
            Contact::Down if self.first.is_none() && self.second.is_none() => {
                self.first = Some(finger);
                Some(Touch::Down(at))
            }
            Contact::Down if self.first.is_some() && !is_first && self.second.is_none() => {
                self.second = Some(finger);
                Some(Touch::Second(at))
            }
            Contact::Move if is_first => Some(Touch::Move(at)),
            Contact::Move if is_second && self.first.is_some() => Some(Touch::Second(at)),
            Contact::Up if is_first => {
                self.first = None;
                Some(Touch::Up(at))
            }
            Contact::Up | Contact::Cancel if is_second => {
                self.second = None;
                self.first.map(|_| Touch::SecondUp)
            }
            Contact::Cancel if is_first => {
                self.first = None;
                Some(Touch::Cancel)
            }
            Contact::Down | Contact::Move | Contact::Up | Contact::Cancel => None,
        }
    }
}
