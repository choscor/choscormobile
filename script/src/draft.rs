use crate::atoms::Atom;
use crate::code::{Code, Handler, Op, Site, Source, Template, Text, Traits};
use crate::lexer::Problem;
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::Cell;

pub use crate::code::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside {
    Found { source: Source, is_constant: bool },
    Nowhere,
}

#[derive(Debug)]
pub struct Draft {
    pub kind: Kind,
    pub traits: Traits,
    pub name: Option<Atom>,
    pub length: u32,
    pub parameters: u32,
    pub locals: u32,
    pub ops: Vec<Op>,
    pub numbers: Vec<f64>,
    pub names: Vec<Atom>,
    pub handlers: Vec<Handler>,
    pub inner: Vec<Self>,
    pub captures: Vec<(Atom, u32)>,
    pub outside: Vec<Outside>,
    pub templates: Vec<Template>,
    pub patterns: Vec<(Atom, Atom)>,
    pub places: Vec<(u32, u32)>,
    pub range: (u32, u32),
    pub declared: Vec<(Atom, bool)>,
}

pub struct Finished {
    pub code: Rc<Code>,
    pub exported: Vec<Atom>,
}

impl Draft {
    pub fn finish(
        self,
        text: &Rc<Text>,
        is_private: &dyn Fn(Atom) -> bool,
    ) -> Result<Finished, Problem> {
        let find = |(name, _): &(Atom, u32)| {
            let place = self.declared.iter().position(|(known, _)| known == name);
            place.map_or(Outside::Nowhere, |place| Outside::Found {
                source: Source::Captured(u32::try_from(place).unwrap_or(0)),
                is_constant: self.declared[place].1,
            })
        };
        let outside: Vec<Outside> = self.captures.iter().map(find).collect();
        let exported = self.declared.iter().map(|(name, _)| *name).collect();
        let code = self.close(&outside, text, is_private)?;
        Ok(Finished { code, exported })
    }

    fn close(
        self,
        outside: &[Outside],
        text: &Rc<Text>,
        is_private: &dyn Fn(Atom) -> bool,
    ) -> Result<Rc<Code>, Problem> {
        let mut names = self.names;
        let mut sources = Vec::new();
        let mut moved = Vec::new();
        for ((name, place), found) in self.captures.iter().zip(outside) {
            match found {
                Outside::Found {
                    source,
                    is_constant,
                } => {
                    let place = u32::try_from(sources.len()).unwrap_or(0);
                    moved.push((Some(place), *is_constant, *name));
                    sources.push(*source);
                }
                Outside::Nowhere => {
                    if is_private(*name) {
                        return Err(Problem {
                            reason: "Private field must be declared in an enclosing class",
                            place: *place,
                        });
                    }
                    moved.push((None, false, *name));
                }
            }
        }
        let mut ops = self.ops;
        for op in &mut ops {
            let (Op::Captured(place)
            | Op::CapturedType(place)
            | Op::CapturedRaw(place)
            | Op::SetCaptured(place)
            | Op::InitCaptured(place)) = *op
            else {
                continue;
            };
            let (moved, is_constant, name) = moved[place as usize];
            let site = u32::try_from(names.len()).unwrap_or(0);
            *op = match (*op, moved) {
                (Op::SetCaptured(_), Some(_)) if is_constant => Op::RefuseConstant(name),
                (Op::SetCaptured(_), Some(place)) => Op::SetCaptured(place),
                (Op::InitCaptured(_), Some(place)) => Op::InitCaptured(place),
                (Op::CapturedRaw(_), Some(place)) => Op::CapturedRaw(place),
                (_, Some(place)) => Op::Captured(place),
                (Op::SetCaptured(_), None) => Op::SetGlobal(site),
                (Op::InitCaptured(_), None) => Op::InitGlobal(site),
                (Op::CapturedType(_), None) => Op::GlobalType(site),
                (_, None) => Op::Global(site),
            };
            if moved.is_none() {
                names.push(name);
            }
        }
        let mut inner = Vec::new();
        for draft in self.inner {
            let outside: Vec<Outside> = draft
                .outside
                .iter()
                .map(|found| match found {
                    Outside::Found {
                        source: Source::Captured(place),
                        is_constant,
                    } => {
                        let (moved, outer_constant, _) = moved[*place as usize];
                        moved.map_or(Outside::Nowhere, |place| Outside::Found {
                            source: Source::Captured(place),
                            is_constant: *is_constant || outer_constant,
                        })
                    }
                    other => *other,
                })
                .collect();
            inner.push(draft.close(&outside, text, is_private)?);
        }
        let site = |name| Site {
            name,
            cache: Cell::default(),
        };
        Ok(Rc::new(Code {
            kind: self.kind,
            traits: self.traits,
            name: self.name,
            length: self.length,
            parameters: self.parameters,
            locals: self.locals,
            ops: ops.into(),
            numbers: self.numbers.into(),
            sites: names.into_iter().map(site).collect::<Box<[Site]>>(),
            handlers: self.handlers.into(),
            inner: inner.into(),
            sources: sources.into(),
            templates: self.templates.into(),
            patterns: self.patterns.into(),
            places: self.places.into(),
            text: text.clone(),
            range: self.range,
        }))
    }
}
