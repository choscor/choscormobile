use crate::outbox::Answer;
use crate::transfer::Encoded;

pub trait Line {
    fn submit(&mut self, message: &Encoded) -> bool;
    fn next_event(&mut self) -> Option<Event>;
    fn acknowledge(&mut self, arrival: Arrival, outcome: Kept);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Arrival(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Answered(Answer),
    Arrived(Arrival, Encoded),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kept {
    Yes,
    NoRoom,
}
