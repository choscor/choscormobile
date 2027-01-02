use super::{Flow, Letters, Mode, Parser, Piece};
use crate::html::tokens::{Tag, is_space};
use alloc::string::String;
use core::mem::take;

const GROUPS: [&str; 3] = ["tbody", "tfoot", "thead"];
const IN_TABLE: [&str; 3] = ["table", "template", "html"];
const IN_GROUP: [&str; 5] = ["tbody", "tfoot", "thead", "template", "html"];
const IN_ROW: [&str; 3] = ["tr", "template", "html"];

impl Parser {
    pub(super) fn in_table(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(..)
                if self.current_is(&["table", "tbody", "template", "tfoot", "thead", "tr"]) =>
            {
                self.table_text.clear();
                self.return_to = self.mode;
                self.mode = Mode::InTableText;
                Flow::Again
            }
            Piece::Comment(_) | Piece::Instruction(..) => self.insert_remark(piece, None),
            Piece::Doctype(_) => Flow::Done,
            Piece::Start(tag) => self.start_in_table(tag, piece),
            Piece::End(tag) => match tag.name.as_str() {
                "table" => {
                    if self.in_table_scope(&["table"]) {
                        self.pop_until(&["table"]);
                        self.reset_mode();
                    }
                    Flow::Done
                }
                "body" | "caption" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot"
                | "th" | "thead" | "tr" => Flow::Done,
                "template" => self.in_head(piece),
                _ => self.fostered(piece),
            },
            Piece::Finished => self.in_body(piece),
            Piece::Text(..) => self.fostered(piece),
        }
    }

    fn fostered(&mut self, piece: Piece<'_>) -> Flow {
        self.fosters = true;
        let flow = self.in_body(piece);
        self.fosters = false;
        flow
    }

    fn start_in_table(&mut self, tag: &Tag, piece: Piece<'_>) -> Flow {
        match tag.name.as_str() {
            "caption" => {
                self.pop_to(&IN_TABLE);
                self.formats.push(None);
                self.insert(tag);
                self.mode = Mode::InCaption;
                Flow::Done
            }
            "colgroup" => {
                self.pop_to(&IN_TABLE);
                self.insert(tag);
                self.mode = Mode::InColumnGroup;
                Flow::Done
            }
            "col" => {
                self.pop_to(&IN_TABLE);
                self.insert_named("colgroup");
                self.mode = Mode::InColumnGroup;
                Flow::Again
            }
            "tbody" | "tfoot" | "thead" => {
                self.pop_to(&IN_TABLE);
                self.insert(tag);
                self.mode = Mode::InTableBody;
                Flow::Done
            }
            "td" | "th" | "tr" => {
                self.pop_to(&IN_TABLE);
                self.insert_named("tbody");
                self.mode = Mode::InTableBody;
                Flow::Again
            }
            "table" => {
                if !self.in_table_scope(&["table"]) {
                    return Flow::Done;
                }
                self.pop_until(&["table"]);
                self.reset_mode();
                Flow::Again
            }
            "style" | "script" | "template" => self.in_head(piece),
            "input" if is_hidden(tag) => {
                self.insert_empty(tag);
                Flow::Done
            }
            "form" => {
                let in_template = self.is_in_template();
                if self.form.is_none() || in_template {
                    let form = self.insert(tag);
                    self.open.pop();
                    if !in_template {
                        self.form = Some(form);
                    }
                }
                Flow::Done
            }
            _ => self.fostered(piece),
        }
    }

    pub(super) fn in_table_text(&mut self, piece: Piece<'_>) -> Flow {
        if let Piece::Text(text, letters) = piece {
            if letters != Letters::Null {
                self.table_text.push_str(text);
            }
            return Flow::Done;
        }
        let text: String = take(&mut self.table_text);
        self.mode = self.return_to;
        if text.chars().all(is_space) {
            if !text.is_empty() {
                self.insert_text(&text);
            }
        } else {
            self.fostered(Piece::Text(&text, Letters::Words));
        }
        Flow::Again
    }

    pub(super) fn in_caption(&mut self, piece: Piece<'_>) -> Flow {
        let (closes, again) = match piece {
            Piece::End(tag) => match tag.name.as_str() {
                "caption" => (true, false),
                "table" => (true, true),
                "body" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th"
                | "thead" | "tr" => return Flow::Done,
                _ => (false, false),
            },
            Piece::Start(tag) => (starts_table_part(&tag.name), true),
            _ => (false, false),
        };
        if !closes {
            return self.in_body(piece);
        }
        if !self.in_table_scope(&["caption"]) {
            return Flow::Done;
        }
        self.close_implied("");
        self.pop_until(&["caption"]);
        self.clear_formats();
        self.mode = Mode::InTable;
        if again { Flow::Again } else { Flow::Done }
    }

    pub(super) fn in_column_group(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(text, Letters::Spaces) => {
                self.insert_text(text);
                return Flow::Done;
            }
            Piece::Comment(_) | Piece::Instruction(..) => return self.insert_remark(piece, None),
            Piece::Doctype(_) => return Flow::Done,
            Piece::Start(tag) => match tag.name.as_str() {
                "html" => return self.in_body(piece),
                "col" => {
                    self.insert_empty(tag);
                    return Flow::Done;
                }
                "template" => return self.in_head(piece),
                _ => {}
            },
            Piece::End(tag) => match tag.name.as_str() {
                "colgroup" => {
                    if self.current_is(&["colgroup"]) {
                        self.open.pop();
                        self.mode = Mode::InTable;
                    }
                    return Flow::Done;
                }
                "col" => return Flow::Done,
                "template" => return self.in_head(piece),
                _ => {}
            },
            Piece::Finished => return self.in_body(piece),
            Piece::Text(..) => {}
        }
        if !self.current_is(&["colgroup"]) {
            return Flow::Done;
        }
        self.open.pop();
        self.mode = Mode::InTable;
        Flow::Again
    }

    pub(super) fn in_table_body(&mut self, piece: Piece<'_>) -> Flow {
        let leaves = match piece {
            Piece::Start(tag) => match tag.name.as_str() {
                "tr" => {
                    self.pop_to(&IN_GROUP);
                    self.insert(tag);
                    self.mode = Mode::InRow;
                    return Flow::Done;
                }
                "th" | "td" => {
                    self.pop_to(&IN_GROUP);
                    self.insert_named("tr");
                    self.mode = Mode::InRow;
                    return Flow::Again;
                }
                "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" => true,
                _ => false,
            },
            Piece::End(tag) => match tag.name.as_str() {
                name @ ("tbody" | "tfoot" | "thead") => {
                    if self.in_table_scope(&[name]) {
                        self.pop_to(&IN_GROUP);
                        self.open.pop();
                        self.mode = Mode::InTable;
                    }
                    return Flow::Done;
                }
                "table" => true,
                "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" | "tr" => {
                    return Flow::Done;
                }
                _ => false,
            },
            _ => false,
        };
        if !leaves {
            return self.in_table(piece);
        }
        if !self.in_table_scope(&GROUPS) {
            return Flow::Done;
        }
        self.pop_to(&IN_GROUP);
        self.open.pop();
        self.mode = Mode::InTable;
        Flow::Again
    }

    pub(super) fn in_row(&mut self, piece: Piece<'_>) -> Flow {
        let again = match piece {
            Piece::Start(tag) => match tag.name.as_str() {
                "th" | "td" => {
                    self.pop_to(&IN_ROW);
                    self.insert(tag);
                    self.mode = Mode::InCell;
                    self.formats.push(None);
                    return Flow::Done;
                }
                "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr" => true,
                _ => return self.in_table(piece),
            },
            Piece::End(tag) => match tag.name.as_str() {
                "tr" => false,
                "table" => true,
                name @ ("tbody" | "tfoot" | "thead") => {
                    if !self.in_table_scope(&[name]) {
                        return Flow::Done;
                    }
                    true
                }
                "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" => {
                    return Flow::Done;
                }
                _ => return self.in_table(piece),
            },
            _ => return self.in_table(piece),
        };
        if !self.in_table_scope(&["tr"]) {
            return Flow::Done;
        }
        self.pop_to(&IN_ROW);
        self.open.pop();
        self.mode = Mode::InTableBody;
        if again { Flow::Again } else { Flow::Done }
    }

    pub(super) fn in_cell(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::End(tag) => match tag.name.as_str() {
                name @ ("td" | "th") => {
                    if self.in_table_scope(&[name]) {
                        self.close_implied("");
                        self.pop_until(&[name]);
                        self.clear_formats();
                        self.mode = Mode::InRow;
                    }
                    Flow::Done
                }
                "body" | "caption" | "col" | "colgroup" | "html" => Flow::Done,
                name @ ("table" | "tbody" | "tfoot" | "thead" | "tr") => {
                    if self.in_table_scope(&[name]) {
                        self.close_cell()
                    } else {
                        Flow::Done
                    }
                }
                _ => self.in_body(piece),
            },
            Piece::Start(tag) if starts_table_part(&tag.name) => {
                if self.in_table_scope(&["td", "th"]) {
                    self.close_cell()
                } else {
                    Flow::Done
                }
            }
            _ => self.in_body(piece),
        }
    }

    fn close_cell(&mut self) -> Flow {
        self.close_implied("");
        self.pop_until(&["td", "th"]);
        self.clear_formats();
        self.mode = Mode::InRow;
        Flow::Again
    }
}

fn starts_table_part(name: &str) -> bool {
    matches!(
        name,
        "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    )
}

pub fn is_hidden(tag: &Tag) -> bool {
    tag.attributes
        .iter()
        .any(|(name, value)| name == "type" && value.eq_ignore_ascii_case("hidden"))
}
