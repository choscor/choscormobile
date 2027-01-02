use super::letters::canonical;
use super::parse::{Node, Parsed};
use super::{Loop, Op, Program};
use crate::letters::Letters;
use alloc::rc::Rc;
use alloc::vec::Vec;

struct Planner {
    ops: Vec<Op>,
    slots: usize,
    is_unicode: bool,
}

pub fn plan(parsed: Parsed) -> Program {
    let mut planner = Planner {
        ops: Vec::new(),
        slots: parsed.groups * 2,
        is_unicode: parsed.is_unicode,
    };
    planner.ops.push(Op::Save(0));
    planner.node(&parsed.node, false);
    planner.ops.extend([Op::Save(1), Op::Matched]);
    Program {
        ops: planner.ops,
        slots: planner.slots,
        groups: parsed.groups,
        names: parsed.names,
        is_unicode: parsed.is_unicode,
    }
}

fn may_be_empty(node: &Node) -> bool {
    match node {
        Node::Letter(..) | Node::Any(_) => false,
        Node::Set(set, _) => set.texts.iter().any(Letters::is_empty),
        Node::Group(inner, _) => may_be_empty(inner),
        Node::Many { node, min, .. } => *min == 0 || may_be_empty(node),
        Node::All(all) => all.iter().all(may_be_empty),
        Node::Either(all) => all.iter().any(may_be_empty),
        _ => true,
    }
}

impl Planner {
    const fn slot(&mut self) -> usize {
        self.slots += 1;
        self.slots - 1
    }

    fn letter(&self, letter: u32, is_loose: bool) -> Op {
        if !is_loose {
            return Op::Letter(letter, false);
        }
        let own = canonical(letter, self.is_unicode);
        let is_alone = super::alike(letter, self.is_unicode).all(|other| other == letter);
        Op::Letter(own, !is_alone)
    }

    fn single(&self, node: &Node) -> Option<Op> {
        Some(match node {
            Node::Letter(letter, is_loose) => self.letter(*letter, *is_loose),
            Node::Any(is_all) => Op::Any(*is_all),
            Node::Set(set, is_loose) if set.texts.is_empty() => Op::Set(set.clone(), *is_loose),
            _ => return None,
        })
    }

    fn node(&mut self, node: &Node, is_back: bool) {
        if let Some(op) = self.single(node) {
            self.ops.push(op);
            return;
        }
        match node {
            Node::Empty | Node::Letter(..) | Node::Any(_) => {}
            Node::Set(set, is_loose) => {
                let mut ways: Vec<Node> = Vec::new();
                for text in &set.texts {
                    let mut place = 0;
                    let mut all = Vec::new();
                    while let Some((letter, size)) = text.letter_at(place) {
                        all.push(Node::Letter(letter, *is_loose));
                        place += size;
                    }
                    ways.push(Node::All(all));
                }
                let plain = super::Set {
                    texts: Vec::new(),
                    ..(**set).clone()
                };
                let short = ways.iter().position(may_be_empty);
                let place = short.unwrap_or(ways.len());
                ways.insert(place, Node::Set(Rc::new(plain), *is_loose));
                self.node(&Node::Either(ways), is_back);
            }
            Node::Start(is_many) => self.ops.push(Op::Start(*is_many)),
            Node::End(is_many) => self.ops.push(Op::End(*is_many)),
            Node::Edge(is_not, is_loose) => self.ops.push(Op::Edge {
                is_not: *is_not,
                is_loose: *is_loose,
            }),
            Node::Group(inner, None) => self.node(inner, is_back),
            Node::Group(inner, Some(group)) => {
                let slot = *group as usize * 2;
                self.ops.push(Op::Save(slot + usize::from(is_back)));
                self.node(inner, is_back);
                self.ops.push(Op::Save(slot + usize::from(!is_back)));
            }
            Node::Back(groups, is_loose) => self.ops.push(Op::Back(groups.clone(), *is_loose)),
            Node::Look {
                node,
                is_behind,
                is_not,
            } => {
                let start = self.ops.len();
                self.ops.push(Op::Matched);
                self.ops.push(Op::Behind(*is_behind));
                self.node(node, *is_behind);
                self.ops.push(Op::Matched);
                let end = self.ops.len();
                let is_not = *is_not;
                self.ops[start] = Op::Look { is_not, end };
            }
            Node::All(all) if is_back => {
                for node in all.iter().rev() {
                    self.node(node, is_back);
                }
            }
            Node::All(all) => {
                for node in all {
                    self.node(node, is_back);
                }
            }
            Node::Either(all) => self.either(all, is_back),
            Node::Many { .. } => self.many(node, is_back),
        }
    }

    fn either(&mut self, all: &[Node], is_back: bool) {
        let mut ends = Vec::new();
        for (place, node) in all.iter().enumerate() {
            if place + 1 == all.len() {
                self.node(node, is_back);
                break;
            }
            let split = self.ops.len();
            self.ops.push(Op::Matched);
            self.node(node, is_back);
            ends.push(self.ops.len());
            self.ops.push(Op::Matched);
            self.ops[split] = Op::Split {
                first: split + 1,
                second: self.ops.len(),
            };
        }
        for end in ends {
            self.ops[end] = Op::Jump(self.ops.len());
        }
    }

    fn many(&mut self, node: &Node, is_back: bool) {
        let Node::Many {
            node,
            min,
            max,
            is_lazy,
            groups,
        } = node
        else {
            return;
        };
        let (min, max, is_lazy) = (*min, *max, *is_lazy);
        if max == 0 {
            return;
        }
        if let Some(op) = self.single(node) {
            self.ops.push(Op::Many { min, max, is_lazy });
            self.ops.push(op);
            return;
        }
        let needs_count = min > 0 || max != usize::MAX && max != 1;
        let start = may_be_empty(node).then(|| self.slot());
        let counter = needs_count.then(|| self.slot());
        if let Some(counter) = counter {
            self.ops.push(Op::Put(counter, 0));
        }
        let head = self.ops.len();
        self.ops.push(Op::Matched);
        if groups.0 < groups.1 {
            self.ops.push(Op::Clear(groups.0, groups.1));
        }
        if let Some(start) = start {
            self.ops.push(Op::Mark(start));
        }
        if let Some(counter) = counter {
            self.ops.push(Op::Count(counter));
        }
        self.node(node, is_back);
        if let Some(start) = start {
            let counter = counter.map(|counter| (counter, min));
            self.ops.push(Op::Moved { start, counter });
        }
        if max != 1 || needs_count {
            self.ops.push(Op::Jump(head));
        }
        let exit = self.ops.len();
        self.ops[head] = match counter {
            Some(counter) => Op::Loop(Loop {
                counter,
                min,
                max,
                is_lazy,
                exit,
            }),
            None if is_lazy => Op::Split {
                first: exit,
                second: head + 1,
            },
            None => Op::Split {
                first: head + 1,
                second: exit,
            },
        };
    }
}
