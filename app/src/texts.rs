use alloc::string::{String, ToString as _};

use crate::{App, AppError, Request};

const DONE: &[&[u8]] = &[b"done"];

pub struct ArrivedText {
    pub key: u32,
    pub from: String,
    pub unix_seconds: i64,
    pub text: String,
    pub is_whole: bool,
}

pub trait Texts {
    fn send(&mut self, number: &str, text: &str) -> Option<u32>;
    fn state(&mut self, sent: u32) -> Option<&'static str>;
    fn next(&mut self) -> Option<ArrivedText>;
    fn keep(&mut self, key: u32) -> bool;
}

impl Request {
    #[must_use]
    pub fn is_about_texts(&self) -> bool {
        self.kind.starts_with("text ")
    }

    #[must_use]
    pub fn waits_for_texts(&self) -> bool {
        self.kind == "text change"
    }
}

impl App {
    pub fn answer_about_texts(
        &mut self,
        request: &Request,
        texts: &mut impl Texts,
    ) -> Result<(), AppError> {
        let number = request.number;
        match request.kind.as_str() {
            "text change" => self.answer(number, DONE),
            "text send" => {
                let text = str::from_utf8(&request.data).unwrap_or_default();
                match texts.send(&request.text, text) {
                    Some(sent) => self.answer(number, &[sent.to_string().as_bytes()]),
                    None => self.answer(number, &[]),
                }
            }
            "text state" => {
                let state = request.text.parse().ok().and_then(|sent| texts.state(sent));
                match state {
                    Some(state) => self.answer(number, &[state.as_bytes()]),
                    None => self.answer(number, &[]),
                }
            }
            "text next" => match texts.next() {
                Some(arrived) => self.answer(
                    number,
                    &[
                        arrived.key.to_string().as_bytes(),
                        arrived.from.as_bytes(),
                        arrived.unix_seconds.to_string().as_bytes(),
                        arrived.text.as_bytes(),
                        if arrived.is_whole { b"whole" } else { b"gaps" },
                    ],
                ),
                None => self.answer(number, &[]),
            },
            "text keep" => {
                let is_kept = request.text.parse().is_ok_and(|key| texts.keep(key));
                self.answer(number, if is_kept { DONE } else { &[] })
            }
            _ => self.answer(number, &[]),
        }
    }
}
