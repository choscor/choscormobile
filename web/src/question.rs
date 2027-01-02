use crate::{Address, Reader};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

pub const MOST_QUESTION_BYTES: usize = 4 << 20;
const MOST_FIELD_BYTES: usize = 32 << 10;
const AGENT: &str = "ChoscorMobile";
const BROWSER: &str = "Mozilla/5.0 (Linux; Mobile) ChoscorMobile/0";
const OWN_FIELDS: [&str; 12] = [
    "accept-encoding",
    "connection",
    "content-length",
    "expect",
    "host",
    "keep-alive",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "user-agent",
];
const SECRET_FIELDS: [&str; 3] = ["authorization", "cookie", "proxy-authorization"];
const FIELDS_OF_BODY: &str = "content-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
    Options,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    Field,
    Body,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    method: Method,
    fields: Vec<(String, String)>,
    body: Vec<u8>,
    is_browsing: bool,
}

impl Method {
    const ALL: [(Self, &str); 7] = [
        (Self::Get, "GET"),
        (Self::Head, "HEAD"),
        (Self::Post, "POST"),
        (Self::Put, "PUT"),
        (Self::Patch, "PATCH"),
        (Self::Delete, "DELETE"),
        (Self::Options, "OPTIONS"),
    ];

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find_map(|(method, known)| (known == name).then_some(method))
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    const fn has_body(self) -> bool {
        matches!(self, Self::Post | Self::Put | Self::Patch)
    }
}

pub fn is_name_of_field(name: &str) -> bool {
    let is_allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte);
    !name.is_empty() && name.bytes().all(is_allowed)
}

pub fn is_value_of_field(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte == b'\t' || byte >= b' ' && byte != 0x7F)
}

impl Question {
    pub fn new(
        method: Method,
        fields: Vec<(String, String)>,
        body: Vec<u8>,
    ) -> Result<Self, Unfit> {
        let bytes: usize = fields
            .iter()
            .map(|(name, value)| name.len() + value.len())
            .sum();
        let is_right = |(name, value): &(String, String)| {
            let is_own = OWN_FIELDS.iter().any(|own| own.eq_ignore_ascii_case(name));
            is_name_of_field(name) && is_value_of_field(value) && !is_own
        };
        if bytes > MOST_FIELD_BYTES || !fields.iter().all(is_right) {
            return Err(Unfit::Field);
        }
        if body.len() > MOST_QUESTION_BYTES || !method.has_body() && !body.is_empty() {
            return Err(Unfit::Body);
        }
        Ok(Self {
            method,
            fields,
            body,
            is_browsing: false,
        })
    }

    #[must_use]
    pub const fn browsing(mut self) -> Self {
        self.is_browsing = true;
        self
    }

    pub(crate) const fn reader(&self) -> Reader {
        let reader = Reader::new(self.method);
        if self.is_browsing {
            reader.for_browsing()
        } else {
            reader
        }
    }

    pub(crate) const fn is_browsing(&self) -> bool {
        self.is_browsing
    }

    #[must_use]
    pub const fn method(&self) -> Method {
        self.method
    }

    #[must_use]
    pub fn to_bytes(&self, address: &Address) -> Vec<u8> {
        let (agent, packing) = if self.is_browsing {
            (BROWSER, "gzip, br\r\nSec-GPC: 1")
        } else {
            (AGENT, "identity")
        };
        let mut head = format!(
            "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {agent}\r\nAccept-Encoding: {packing}\r\nConnection: close\r\n",
            self.method.name(),
            address.path(),
            address.place(),
        );
        if self.method.has_body() {
            let _ = write!(head, "Content-Length: {}\r\n", self.body.len());
        }
        for (name, value) in &self.fields {
            let _ = write!(head, "{name}: {value}\r\n");
        }
        head += "\r\n";
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }

    pub(crate) fn forget_secrets(&mut self) {
        self.fields.retain(|(name, _)| {
            !SECRET_FIELDS
                .iter()
                .any(|secret| secret.eq_ignore_ascii_case(name))
        });
    }

    pub(crate) fn only_get(&mut self) {
        if self.method != Method::Head {
            self.method = Method::Get;
        }
        self.body = Vec::new();
        self.fields.retain(|(name, _)| {
            let start = name.get(..FIELDS_OF_BODY.len());
            !start.is_some_and(|start| start.eq_ignore_ascii_case(FIELDS_OF_BODY))
        });
    }
}
