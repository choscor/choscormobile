use crate::Method;
use crate::chunks::{Chunks, Step};
use crate::question::{is_name_of_field, is_value_of_field};
use alloc::string::String;
use alloc::vec::Vec;

pub const MOST_HEAD_BYTES: usize = 32 << 10;
pub const MOST_FIELDS: usize = 128;
pub const MOST_BODY_BYTES: usize = 8 << 20;
pub const MOST_BROWSED_BYTES: usize = 4 << 20;
const END_OF_HEAD: &[u8] = b"\r\n\r\n";
const MOST_EARLY_ANSWERS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damage {
    Malformed,
    TooLarge,
    CutOff,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub fields: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    Head,
    Counted { left: usize },
    Chunked(Chunks),
    UntilTheEnd,
    Done,
}

#[derive(Clone, Debug)]
pub struct Reader {
    method: Method,
    most: usize,
    stage: Stage,
    head: Vec<u8>,
    early: usize,
    answer: Answer,
}

impl Answer {
    #[must_use]
    pub fn field(&self, wanted: &str) -> Option<&str> {
        let mut found = self.fields_named(wanted);
        found.next()
    }

    fn fields_named(&self, wanted: &str) -> impl Iterator<Item = &str> {
        let fields = self.fields.iter();
        fields
            .filter(move |(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, value)| value.as_str())
    }
}

impl Reader {
    #[must_use]
    pub const fn new(method: Method) -> Self {
        Self {
            method,
            most: MOST_BODY_BYTES,
            stage: Stage::Head,
            head: Vec::new(),
            early: 0,
            answer: Answer {
                status: 0,
                fields: Vec::new(),
                body: Vec::new(),
            },
        }
    }

    #[must_use]
    pub(crate) const fn for_browsing(mut self) -> Self {
        self.most = MOST_BROWSED_BYTES;
        self
    }

    pub(crate) const fn held(&self) -> usize {
        self.answer.body.len()
    }

    pub fn receive(&mut self, mut bytes: &[u8]) -> Result<bool, Damage> {
        while !bytes.is_empty() && self.stage != Stage::Done {
            let used = self.take(bytes)?;
            bytes = &bytes[used..];
        }
        Ok(self.stage == Stage::Done)
    }

    pub fn finish(mut self) -> Result<Answer, Damage> {
        if self.stage == Stage::UntilTheEnd {
            self.stage = Stage::Done;
        }
        if self.stage == Stage::Done {
            Ok(self.answer)
        } else {
            Err(Damage::CutOff)
        }
    }

    fn take(&mut self, bytes: &[u8]) -> Result<usize, Damage> {
        match &mut self.stage {
            Stage::Head => self.take_head(bytes),
            Stage::Counted { left } => {
                let count = bytes.len().min(*left);
                *left -= count;
                if *left == 0 {
                    self.stage = Stage::Done;
                }
                self.keep(&bytes[..count])
            }
            Stage::Chunked(chunks) => {
                let step = chunks.step(bytes).ok_or(Damage::Malformed)?;
                if chunks.are_done() {
                    self.stage = Stage::Done;
                }
                match step {
                    Step::Skip(count) => Ok(count),
                    Step::Take(count) => self.keep(&bytes[..count]),
                }
            }
            Stage::UntilTheEnd => self.keep(bytes),
            Stage::Done => Ok(bytes.len()),
        }
    }

    fn keep(&mut self, bytes: &[u8]) -> Result<usize, Damage> {
        if bytes.len() > self.most - self.answer.body.len() {
            return Err(Damage::TooLarge);
        }
        self.answer.body.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn take_head(&mut self, bytes: &[u8]) -> Result<usize, Damage> {
        let before = self.head.len();
        let part = &bytes[..bytes.len().min(MOST_HEAD_BYTES - before)];
        self.head.extend_from_slice(part);
        let start = before.saturating_sub(END_OF_HEAD.len() - 1);
        let mut places = self.head[start..].windows(END_OF_HEAD.len());
        let Some(end) = places.position(|place| place == END_OF_HEAD) else {
            return if self.head.len() == MOST_HEAD_BYTES {
                Err(Damage::TooLarge)
            } else {
                Ok(part.len())
            };
        };
        let end = start + end;
        let head = core::mem::take(&mut self.head);
        self.read_head(&head[..end])?;
        Ok(end + END_OF_HEAD.len() - before)
    }

    fn read_head(&mut self, head: &[u8]) -> Result<(), Damage> {
        let head = head
            .iter()
            .map(|byte| char::from(*byte))
            .collect::<String>();
        let mut lines = head.split("\r\n");
        self.answer.status = lines
            .next()
            .and_then(read_status)
            .ok_or(Damage::Malformed)?;
        self.answer.fields = Vec::new();
        for line in lines {
            if self.answer.fields.len() == MOST_FIELDS {
                return Err(Damage::TooLarge);
            }
            let field = read_field(line).ok_or(Damage::Malformed)?;
            self.answer.fields.push(field);
        }
        if (100..200).contains(&self.answer.status) {
            self.early += 1;
            let goes_on = self.answer.status != 101 && self.early <= MOST_EARLY_ANSWERS;
            return if goes_on {
                Ok(())
            } else {
                Err(Damage::Malformed)
            };
        }
        self.stage = self.stage_of_body()?;
        Ok(())
    }

    fn stage_of_body(&self) -> Result<Stage, Damage> {
        let Answer { status, .. } = self.answer;
        if self.method == Method::Head || matches!(status, 204 | 304) {
            return Ok(Stage::Done);
        }
        let mut lengths = self.answer.fields_named("content-length");
        let mut codings = self.answer.fields_named("transfer-encoding");
        if let Some(coding) = codings.next() {
            let is_plain = coding.eq_ignore_ascii_case("chunked")
                && codings.next().is_none()
                && lengths.next().is_none();
            return if is_plain {
                Ok(Stage::Chunked(Chunks::new()))
            } else {
                Err(Damage::Malformed)
            };
        }
        let Some(length) = lengths.next() else {
            return Ok(Stage::UntilTheEnd);
        };
        let is_plain = !length.is_empty() && length.bytes().all(|digit| digit.is_ascii_digit());
        if !is_plain || lengths.any(|other| other != length) {
            return Err(Damage::Malformed);
        }
        match length.parse() {
            Ok(0) => Ok(Stage::Done),
            Ok(left) if left <= self.most => Ok(Stage::Counted { left }),
            _ => Err(Damage::TooLarge),
        }
    }
}

fn read_status(line: &str) -> Option<u16> {
    let rest = line.strip_prefix("HTTP/1.")?;
    let rest = rest.strip_prefix(['0', '1'])?.strip_prefix(' ')?;
    let (digits, reason) = rest.split_at_checked(3)?;
    let is_plain = digits.bytes().all(|digit| digit.is_ascii_digit())
        && (reason.is_empty() || reason.starts_with(' '));
    digits
        .parse()
        .ok()
        .filter(|status| is_plain && (100..600).contains(status))
}

fn read_field(line: &str) -> Option<(String, String)> {
    let (name, value) = line.split_once(':')?;
    let value = value.trim_matches([' ', '\t']);
    (is_name_of_field(name) && is_value_of_field(value)).then(|| (name.into(), value.into()))
}
