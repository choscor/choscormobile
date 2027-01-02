use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_ui::{Picture, PictureLimits, Point as Dot, Scene};

use crate::address;
use crate::board;
use crate::css::conditions::{self, Surroundings};
use crate::css::kinds::{ContainerKind, ContentPart, Contents, Image};
use crate::css::properties::Style;
use crate::css::selectors::{Situation, input_kind};
use crate::css::sheet::{self, Sheet};
use crate::css::tokens::Cursor;
use crate::digest;
use crate::dom::{Document, Element, NodeId, Space};
use crate::family::Family;
use crate::fonts::Fonts;
use crate::html;
use crate::layout::tree::{Builder, Natural, Tree};
use crate::layout::{Fragment, Layouter, Piece, Point};
use crate::paint::{Painted, Painter, Scrolls, Shown};
use crate::style::{Container, Origin, Rules, Styler, Styles, Wardrobe, Worn, plain_sheet};
use crate::svg::{Drawing, Sprite, linked};
use crate::woff;

const MOST_SKETCHED: f32 = 2048.0;
const DEEPEST_IMPORT: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sheet,
    Picture,
    Face,
    Sprite,
    Script,
}

enum Resource {
    Asked(Kind),
    Missing,
    Sheet(Rc<Sheet>),
    Picture(Shown),
    Face,
    Sprite(Rc<Sprite>),
}

pub struct Page {
    pub address: String,
    own_address: String,
    pub family: Family,
    pub document: Document,
    pub situation: Situation,
    pub fonts: Fonts,
    around: Surroundings,
    resources: BTreeMap<Rc<str>, Resource>,
    inline: BTreeMap<NodeId, (String, Rc<Sheet>)>,
    wants: Vec<(Kind, Rc<str>)>,
    containers: BTreeMap<NodeId, Container>,
    rules: BTreeMap<NodeId, Vec<Rc<str>>>,
    pub adopted: Vec<NodeId>,
    pub files: BTreeMap<String, (String, Rc<[u8]>)>,
    touches: u64,
    own_files: BTreeSet<Rc<str>>,
    has_new_picture: bool,
    drawn: Option<((u64, u64), Rc<Drawn>)>,
}

pub struct Drawn {
    pub tree: Tree,
    pub root: Rc<Fragment>,
    pub styles: Styles,
}

impl Page {
    #[must_use]
    pub fn new(address: &str, text: &str, around: Surroundings) -> Self {
        let document = html::parse(text, around.runs_scripts);
        Self::of(address, document, around)
    }

    #[must_use]
    pub fn of(address: &str, document: Document, around: Surroundings) -> Self {
        let mut page = Self {
            address: String::from(address),
            own_address: String::from(address),
            family: Family::default(),
            document,
            situation: Situation::default(),
            fonts: Fonts::new(around.density),
            around,
            resources: BTreeMap::new(),
            inline: BTreeMap::new(),
            wants: Vec::new(),
            containers: BTreeMap::new(),
            rules: BTreeMap::new(),
            adopted: Vec::new(),
            files: BTreeMap::new(),
            touches: 0,
            own_files: BTreeSet::new(),
            has_new_picture: false,
            drawn: None,
        };
        page.rebase();
        page
    }

    pub fn join(&mut self, family: Family) {
        self.family = family;
        self.rebase();
    }

    #[must_use]
    pub fn own_address(&self) -> &str {
        &self.own_address
    }

    pub fn rebase(&mut self) {
        let own = self.family.base.as_ref().unwrap_or(&self.own_address);
        let found = self.document.descendants(Document::ROOT).find_map(|id| {
            let element = self
                .document
                .element(id)
                .filter(|element| element.is("base"))?;
            address::join(own, element.attribute("href")?)
        });
        self.address = found.unwrap_or_else(|| own.clone());
    }

    pub fn moved(&mut self, address: &str) {
        self.own_address = String::from(address);
        self.rebase();
    }

    #[must_use]
    pub fn wants(&mut self) -> Vec<(Kind, Rc<str>)> {
        core::mem::take(&mut self.wants)
    }

    fn ask(&mut self, kind: Kind, address: &str) {
        if address.is_empty() || address.starts_with('#') || self.resources.contains_key(address) {
            return;
        }
        let address: Rc<str> = Rc::from(address);
        self.resources
            .insert(Rc::clone(&address), Resource::Asked(kind));
        if let Some(data) = address.strip_prefix("data:") {
            let found = data_of(data);
            self.give(kind, &address, found.as_deref());
            return;
        }
        if let Some((_, data)) = self.files.get(&*address).cloned() {
            self.give(kind, &address, Some(&data));
            return;
        }
        self.wants.push((kind, address));
    }

    pub const fn resize(&mut self, view: Point, density: f32) {
        self.touch();
        self.around.view = view;
        self.around.density = density;
    }

    #[must_use]
    pub fn is_intact(&self, address: &str, data: &[u8]) -> bool {
        let ids = self.document.deep(Document::ROOT);
        let mut elements = ids.iter().filter_map(|id| self.document.element(*id));
        elements.all(|element| {
            let Some(wanted) = element.attribute("integrity") else {
                return true;
            };
            let name = if element.is("script") { "src" } else { "href" };
            let target = element.attribute(name);
            let whole = target.and_then(|target| address::join(&self.address, target));
            whole.as_deref() != Some(address) || digest::is_intact(wanted, data)
        })
    }

    pub fn give(&mut self, kind: Kind, address: &str, data: Option<&[u8]>) {
        let resource = match (kind, data) {
            (_, None) | (Kind::Script, _) => Resource::Missing,
            (Kind::Sheet, Some(data)) => {
                let text = address::rooted(&String::from_utf8_lossy(data), address);
                Resource::Sheet(Rc::new(Sheet::read(&text)))
            }
            (Kind::Picture, Some(data)) => {
                shown(data, self.around).map_or(Resource::Missing, Resource::Picture)
            }
            (Kind::Sprite, Some(data)) => {
                let text = String::from_utf8_lossy(data);
                Resource::Sprite(Rc::new(Sprite::read(&text, self.around)))
            }
            (Kind::Face, Some(data)) => {
                let faces: Vec<_> = self
                    .worn()
                    .iter()
                    .flat_map(|worn| worn.sheet.faces.clone())
                    .filter(|face| face.sources.iter().any(|source| *source.0 == *address))
                    .collect();
                let data = woff::open(data).unwrap_or_default();
                let mut is_used = false;
                for face in faces {
                    is_used |= self.fonts.add(face, data.clone());
                }
                if is_used {
                    Resource::Face
                } else {
                    Resource::Missing
                }
            }
        };
        self.resources.insert(Rc::from(address), resource);
        self.touch();
    }

    fn sheet_at(
        &mut self,
        address: &str,
        media: &str,
        layer: Option<Rc<str>>,
        depth: u8,
        out: &mut Vec<Worn>,
    ) {
        self.ask(Kind::Sheet, address);
        if let Some(Resource::Sheet(sheet)) = self.resources.get(address) {
            let sheet = Rc::clone(sheet);
            self.wear(sheet, media, layer, depth, out);
        }
    }

    fn wear(
        &mut self,
        sheet: Rc<Sheet>,
        media: &str,
        layer: Option<Rc<str>>,
        depth: u8,
        out: &mut Vec<Worn>,
    ) {
        if let Some(depth) = depth.checked_sub(1) {
            for import in &sheet.imports {
                let layer = import.layer.clone().or_else(|| layer.clone());
                if conditions::media(Cursor::new(&import.media), &self.around) {
                    self.sheet_at(&import.address, &import.media, layer, depth, out);
                }
            }
        }
        out.push(Worn {
            origin: Origin::Author,
            sheet,
            media: Rc::from(media),
            layer,
        });
    }

    fn worn(&mut self) -> Vec<Worn> {
        let mut out = alloc::vec![plain_sheet()];
        self.wear_in(Document::ROOT, &mut out);
        for id in self.adopted.clone() {
            self.wear_own(id, "", &mut out);
        }
        out
    }

    fn shadow_rules(&mut self) -> BTreeMap<NodeId, Rc<Rules>> {
        let mut known: Vec<(Vec<Worn>, Rc<Rules>)> = Vec::new();
        let mut found = BTreeMap::new();
        let shadows = self.document.shadows.iter();
        let shadows: Vec<(NodeId, Vec<NodeId>)> = shadows
            .filter(|(root, _)| self.document.top_of(**root) == Document::ROOT)
            .map(|(root, shadow)| (*root, shadow.sheets.clone()))
            .collect();
        for (root, sheets) in shadows {
            let mut worn = Vec::new();
            self.wear_in(root, &mut worn);
            for id in sheets {
                self.wear_own(id, "", &mut worn);
            }
            let same = known.iter().find(|(other, _)| {
                other.len() == worn.len()
                    && other.iter().zip(&worn).all(|(one, two)| {
                        Rc::ptr_eq(&one.sheet, &two.sheet)
                            && one.media == two.media
                            && one.layer == two.layer
                    })
            });
            let rules = if let Some((_, rules)) = same {
                Rc::clone(rules)
            } else {
                let rules = Rc::new(Rules::new(&worn, &self.around));
                known.push((worn, Rc::clone(&rules)));
                rules
            };
            found.insert(root, rules);
        }
        found
    }

    fn wear_in(&mut self, root: NodeId, out: &mut Vec<Worn>) {
        let ids: Vec<NodeId> = self.document.descendants(root).collect();
        for id in ids {
            let Some(element) = self.document.element(id) else {
                continue;
            };
            let media = String::from(element.attribute("media").unwrap_or_default());
            if &*element.name == "style" {
                self.wear_own(id, &media, out);
            } else if is_sheet(element)
                && let Some(target) = element.attribute("href")
                && let Some(target) = address::join(&self.address, target)
            {
                self.sheet_at(&target, &media, None, DEEPEST_IMPORT, out);
            }
        }
    }

    fn wear_own(&mut self, id: NodeId, media: &str, out: &mut Vec<Worn>) {
        let text = self.sheet_text(id);
        let sheet = match self.inline.get(&id) {
            Some((known, sheet)) if *known == text => Rc::clone(sheet),
            _ => {
                let mut known = self.inline.values();
                let sheet = match known.find(|(known, _)| *known == text) {
                    Some((_, sheet)) => Rc::clone(sheet),
                    None => Rc::new(Sheet::read(&address::rooted(&text, &self.address))),
                };
                self.inline.insert(id, (text, Rc::clone(&sheet)));
                sheet
            }
        };
        self.wear(sheet, media, None, DEEPEST_IMPORT, out);
    }

    fn sheet_text(&self, id: NodeId) -> String {
        match self.rules.get(&id) {
            Some(rules) => rules.concat(),
            None => self.document.text(id),
        }
    }

    pub fn rules_of(&mut self, id: NodeId) -> &mut Vec<Rc<str>> {
        let Self {
            rules, document, ..
        } = self;
        rules
            .entry(id)
            .or_insert_with(|| sheet::split(&document.text(id)))
    }

    pub fn forget_rules(&mut self, id: NodeId) {
        self.rules.remove(&id);
    }

    #[must_use]
    pub const fn view(&self) -> Point {
        self.around.view
    }

    #[must_use]
    pub const fn around(&self) -> &Surroundings {
        &self.around
    }

    #[must_use]
    pub fn source_of(&self, id: NodeId) -> Option<String> {
        let source = self.source(id, self.document.element(id)?)?;
        address::join(&self.address, &source)
    }

    pub fn ask_for(&mut self, id: NodeId) -> Option<String> {
        let source = self.source_of(id)?;
        self.ask(Kind::Picture, &source);
        Some(source)
    }

    pub fn ask_sheet(&mut self, address: &str) {
        self.ask(Kind::Sheet, address);
    }

    pub fn is_waiting_for_sheets(&mut self) -> bool {
        let ids = self.document.deep(Document::ROOT);
        let addresses: Vec<String> = ids
            .into_iter()
            .filter_map(|id| {
                let element = self.document.element(id).filter(|held| is_sheet(held))?;
                let media = element.attribute("media").unwrap_or_default();
                let is_worn = conditions::media(Cursor::new(media), &self.around);
                is_worn.then(|| address::join(&self.address, element.attribute("href")?))?
            })
            .collect();
        addresses.iter().any(|address| {
            self.ask(Kind::Sheet, address);
            matches!(self.resources.get(&**address), Some(Resource::Asked(_)))
        })
    }

    #[must_use]
    pub fn state_of(&self, address: &str) -> Option<bool> {
        match self.resources.get(address)? {
            Resource::Asked(_) => None,
            Resource::Missing => Some(false),
            _ => Some(true),
        }
    }

    #[must_use]
    pub fn is_settled(&self, id: NodeId) -> bool {
        let source = self.source_of(id);
        source.is_none_or(|source| self.state_of(&source).is_some())
    }

    #[must_use]
    pub fn is_waiting(&self) -> bool {
        let mut all = self.resources.values();
        self.family.is_waiting || all.any(|resource| matches!(resource, Resource::Asked(_)))
    }

    #[must_use]
    pub fn is_waiting_for_faces(&self) -> bool {
        let mut all = self.resources.values();
        all.any(|resource| matches!(resource, Resource::Asked(Kind::Sheet | Kind::Face)))
    }

    #[must_use]
    pub fn natural_size(&self, id: NodeId) -> Option<Point> {
        Some(match self.picture(&self.source_of(id)?)? {
            Shown::Picture(picture) => {
                let size = picture.size();
                (size.width, size.height)
            }
            Shown::Drawing(drawing) => {
                let natural = drawing.natural;
                (natural.width?, natural.height?)
            }
        })
    }

    pub fn trust(&mut self, address: &str) {
        self.own_files.insert(Rc::from(address));
    }

    pub fn picture_of(&mut self, id: NodeId) -> Option<(Picture, bool)> {
        let source = self.source_of(id)?;
        let is_open = ["data:", "blob:"]
            .iter()
            .any(|start| source.starts_with(start))
            || self.own_files.contains(&*source);
        let picture = match self.picture(&source)?.clone() {
            Shown::Picture(picture) => picture,
            Shown::Drawing(drawing) => self.sketched(&drawing),
        };
        Some((picture, is_open))
    }

    #[must_use]
    pub fn is_lost(&self, id: NodeId) -> bool {
        let source = self.source_of(id);
        source.is_some_and(|source| self.state_of(&source) == Some(false))
    }

    pub fn picture_in(&mut self, file: &[u8]) -> Option<Picture> {
        Some(match shown(file, self.around)? {
            Shown::Picture(picture) => picture,
            Shown::Drawing(drawing) => self.sketched(&drawing),
        })
    }

    fn sketched(&mut self, drawing: &Drawing) -> Picture {
        let natural = drawing.natural;
        let size = (
            natural.width.unwrap_or(300.0).clamp(1.0, MOST_SKETCHED),
            natural.height.unwrap_or(150.0).clamp(1.0, MOST_SKETCHED),
        );
        let drawn = self.drawn();
        let pictures = |_: &str| None;
        let scrolls = Scrolls::new();
        let painter = Painter::new(&drawn.tree, &self.fonts, &pictures, 1.0, &scrolls);
        let marks = painter.sketch(drawing, size);
        let setter = self.fonts.setter();
        board::drawn(setter, marks, size)
    }

    pub fn show_board(&mut self, id: NodeId, picture: Picture) {
        let address: Rc<str> = Rc::from(alloc::format!("canvas:{}", id.number()));
        let size = picture.size();
        let known = self.picture(&address);
        let is_known = matches!(known, Some(Shown::Picture(known)) if known.size() == size);
        let shown = Resource::Picture(Shown::Picture(picture));
        self.resources.insert(Rc::clone(&address), shown);
        self.situation.sources.insert(id, address);
        if is_known {
            self.has_new_picture = true;
        } else {
            self.touch();
        }
    }

    pub fn forget_board(&mut self, id: NodeId) {
        let address = alloc::format!("canvas:{}", id.number());
        self.resources.remove(&*address);
    }

    pub const fn has_new_picture(&mut self) -> bool {
        core::mem::replace(&mut self.has_new_picture, false)
    }

    pub const fn touch(&mut self) {
        self.touches += 1;
    }

    #[must_use]
    pub const fn choices(&self) -> u64 {
        self.touches
    }

    pub fn forget(&mut self, is_alive: &dyn Fn(NodeId) -> bool) {
        let situation = &mut self.situation;
        situation.checked.retain(|id, _| is_alive(*id));
        situation.values.retain(|id, _| is_alive(*id));
        situation.sources.retain(|id, _| is_alive(*id));
        situation.problems.retain(|id, _| is_alive(*id));
        situation.modal.retain(|id| is_alive(*id));
        situation.defined.retain(|id| is_alive(*id));
        situation.states.retain(|id, _| is_alive(*id));
        for held in [&mut situation.target, &mut situation.focused] {
            *held = held.filter(|id| is_alive(*id));
        }
        self.family.forget(is_alive);
        self.inline.retain(|id, _| is_alive(*id));
        self.rules.retain(|id, _| is_alive(*id));
        self.containers.retain(|id, _| is_alive(*id));
    }

    #[must_use]
    pub fn is_arranged(&self) -> bool {
        let now = (self.document.changes(), self.touches);
        self.drawn.as_ref().is_some_and(|(at, _)| *at == now)
    }

    pub fn drawn(&mut self) -> Rc<Drawn> {
        let now = (self.document.changes(), self.touches);
        if let Some((at, drawn)) = &self.drawn
            && *at == now
        {
            return Rc::clone(drawn);
        }
        self.drawn = None;
        let drawn = Rc::new(self.arrange());
        self.drawn = Some((now, Rc::clone(&drawn)));
        drawn
    }

    #[must_use]
    pub fn last_style(&self, id: NodeId) -> Option<Rc<Style>> {
        let (_, drawn) = self.drawn.as_ref()?;
        drawn.styles.of(id).cloned()
    }

    fn sources(&mut self) {
        let mut found = Vec::new();
        for id in self.document.deep(Document::ROOT) {
            let Some(element) = self.document.element(id) else {
                continue;
            };
            let is_picture = element.is("img")
                || element.is("input") && input_kind(element) == "image"
                || element.is("video")
                || element.is("embed")
                || element.is("object")
                || element.space == Space::Svg && matches!(&*element.name, "image" | "use");
            if is_picture
                && let Some(source) = self.source(id, element)
                && let Some(source) = address::join(&self.address, &source)
            {
                found.push((id, source));
            }
        }
        for (id, source) in found {
            let is_sprite = self
                .document
                .element(id)
                .is_some_and(|element| &*element.name == "use");
            if is_sprite {
                let file = source.split('#').next().unwrap_or_default();
                self.ask(Kind::Sprite, file);
            } else {
                self.ask(Kind::Picture, &source);
            }
            self.situation.sources.insert(id, Rc::from(source));
        }
    }

    fn source(&self, id: NodeId, element: &Element) -> Option<String> {
        if element.space == Space::Svg {
            return linked(element)
                .filter(|address| !address.trim_start().starts_with('#'))
                .map(String::from);
        }
        for (name, attribute) in [("video", "poster"), ("embed", "src"), ("object", "data")] {
            if element.is(name) {
                return element.attribute(attribute).map(String::from);
            }
        }
        if let Some(parent) = self.document.parent(id)
            && self
                .document
                .element(parent)
                .is_some_and(|parent| parent.is("picture"))
        {
            for child in self.document.children(parent) {
                let Some(source) = self.document.element(child) else {
                    continue;
                };
                if child == id {
                    break;
                }
                let fits = source.is("source")
                    && source
                        .attribute("media")
                        .is_none_or(|media| conditions::media(Cursor::new(media), &self.around))
                    && source.attribute("type").is_none_or(is_known_picture);
                if fits
                    && let Some(set) = source.attribute("srcset")
                    && let Some(chosen) = self.chosen(set, source.attribute("sizes"))
                {
                    return Some(chosen);
                }
            }
        }
        element
            .attribute("srcset")
            .and_then(|set| self.chosen(set, element.attribute("sizes")))
            .or_else(|| element.attribute("src").map(String::from))
            .filter(|source| !source.trim().is_empty())
    }

    fn chosen(&self, set: &str, sizes: Option<&str>) -> Option<String> {
        let width = self.slot(sizes);
        let mut best: Option<(f32, &str)> = None;
        for candidate in candidates(set) {
            let (address, detail) = candidate;
            let density = match detail.split_at_checked(detail.len().saturating_sub(1)) {
                Some((number, "w")) => number.parse::<f32>().ok()? / width.max(1.0),
                Some((number, "x")) => number.parse().ok()?,
                _ => 1.0,
            };
            let wanted = self.around.density;
            let is_better = best.is_none_or(|(known, _)| {
                if known >= wanted {
                    density >= wanted && density < known
                } else {
                    density > known
                }
            });
            if is_better {
                best = Some((density, address));
            }
        }
        best.map(|(_, address)| String::from(address))
    }

    fn slot(&self, sizes: Option<&str>) -> f32 {
        let view = self.around.view.0;
        let Some(sizes) = sizes else {
            return view;
        };
        for entry in sizes.split(',') {
            let entry = entry.trim();
            let split = entry.rfind(')').map_or(0, |place| place + 1);
            let (media, length) = entry.split_at_checked(split).unwrap_or(("", entry));
            let (media, length) = if length.trim().is_empty() {
                ("", entry)
            } else {
                (media, length.trim())
            };
            if !media.is_empty() && !conditions::media(Cursor::new(media), &self.around) {
                continue;
            }
            let share = |unit: &str, whole: f32| {
                let number = length.strip_suffix(unit)?.parse::<f32>().ok()?;
                Some(number * whole)
            };
            return share("vw", view / 100.0)
                .or_else(|| share("px", 1.0))
                .or_else(|| share("em", 16.0))
                .unwrap_or(view);
        }
        view
    }

    fn faces(&mut self, worn: &[Worn]) {
        let mut wanted = Vec::new();
        for face in worn.iter().flat_map(|worn| &worn.sheet.faces) {
            let source = face.sources.iter().find(|(address, format)| {
                let is_known = format.as_ref().map_or_else(
                    || {
                        let plain = address.split(['?', '#']).next().unwrap_or_default();
                        plain
                            .rsplit_once('.')
                            .is_none_or(|(_, end)| !matches!(end, "eot" | "svg"))
                    },
                    |format| {
                        matches!(
                            format.to_ascii_lowercase().as_str(),
                            "truetype" | "opentype" | "woff" | "woff2"
                        )
                    },
                );
                is_known && !matches!(self.resources.get(address), Some(Resource::Missing))
            });
            if let Some((address, _)) = source {
                wanted.push(Rc::clone(address));
            }
        }
        for address in wanted {
            self.ask(Kind::Face, &address);
        }
    }

    fn ground_pictures(&mut self, tree: &Tree) {
        let mut wanted: Vec<Rc<str>> = Vec::new();
        for found in &tree.boxes {
            let style = &found.style;
            let images = style
                .paint
                .background_image
                .iter()
                .chain(style.effects.mask_image.iter())
                .chain([&style.text.list_image]);
            for image in images {
                if let Image::Address(address) = image {
                    wanted.push(Rc::clone(address));
                }
            }
            if let Contents::Parts(parts) = &style.shape.contents {
                for part in parts.iter() {
                    if let ContentPart::Image(address) = part {
                        wanted.push(Rc::clone(address));
                    }
                }
            }
        }
        for address in wanted {
            self.ask(Kind::Picture, &address);
        }
    }

    fn picture(&self, address: &str) -> Option<&Shown> {
        match self.resources.get(address) {
            Some(Resource::Picture(picture)) => Some(picture),
            _ => None,
        }
    }

    pub fn arrange(&mut self) -> Drawn {
        let worn = self.worn();
        self.faces(&worn);
        self.sources();
        let shadows = self.shadow_rules();
        let main = Rules::new(&worn, &self.around);
        let rules = Wardrobe { main, shadows };
        let mut drawn = self.pass(&rules);
        let containers = sizes(&drawn);
        let has_changed = containers.len() != self.containers.len()
            || containers
                .iter()
                .zip(&self.containers)
                .any(|(one, two)| one.0 != two.0 || one.1.size != two.1.size);
        if has_changed {
            self.containers = containers;
            drawn = self.pass(&rules);
        }
        self.ground_pictures(&drawn.tree);
        drawn
    }

    fn pass(&self, rules: &Wardrobe) -> Drawn {
        let found = Styler::new(
            &self.document,
            rules,
            &self.situation,
            self.around,
            &self.containers,
        );
        let styles = found.all();
        let pictures = |address: &str| {
            Some(match self.picture(address)? {
                Shown::Picture(picture) => {
                    let size = picture.size();
                    Natural::of(size.width, size.height)
                }
                Shown::Drawing(drawing) => drawing.natural,
            })
        };
        let sprites = |address: &str| match self.resources.get(address) {
            Some(Resource::Sprite(sprite)) => Some(Rc::clone(sprite)),
            _ => None,
        };
        let dresser = |id, parent: Option<&Rc<Style>>| found.under(id, parent, &styles);
        let tree = Builder::new(
            &self.document,
            &styles,
            &self.situation,
            &pictures,
            &dresser,
            &sprites,
        )
        .build();
        let root = Layouter::new(&tree, &self.fonts, self.around.view).run();
        Drawn { tree, root, styles }
    }

    #[must_use]
    pub fn paint(&self, drawn: &Drawn, scroll: Dot) -> Scene {
        self.paint_tall(drawn, scroll, self.around.view.1)
    }

    #[must_use]
    pub fn paint_tall(&self, drawn: &Drawn, scroll: Dot, height: f32) -> Scene {
        let Painted {
            below: mut marks,
            above,
            ..
        } = self.show(drawn, (scroll.x, scroll.y), height, &Scrolls::new());
        marks.extend(above);
        Scene {
            marks,
            ..Scene::default()
        }
    }

    #[must_use]
    pub fn show(&self, drawn: &Drawn, scroll: Point, height: f32, scrolls: &Scrolls) -> Painted {
        let pictures = |address: &str| self.picture(address).cloned();
        let scale = self.around.density;
        Painter::new(&drawn.tree, &self.fonts, &pictures, scale, scrolls).paint(
            &drawn.root,
            scroll,
            (self.around.view.0, height),
        )
    }
}

fn shown(data: &[u8], around: Surroundings) -> Option<Shown> {
    if let Ok(picture) = Picture::decode_within(data, &PictureLimits::NONE) {
        return Some(Shown::Picture(picture));
    }
    let text = String::from_utf8_lossy(data);
    text.contains("<svg").then_some(())?;
    let drawing = Sprite::read(&text, around).whole()?;
    Some(Shown::Drawing(Rc::new(drawing)))
}

pub(crate) fn is_sheet(element: &Element) -> bool {
    let rel = element.attribute("rel").unwrap_or_default();
    let has = |wanted: &str| {
        rel.split_ascii_whitespace()
            .any(|word| word.eq_ignore_ascii_case(wanted))
    };
    element.is("link")
        && has("stylesheet")
        && !has("alternate")
        && element.attribute("disabled").is_none()
}

fn is_known_picture(kind: &str) -> bool {
    matches!(
        kind.trim(),
        "image/png" | "image/jpeg" | "image/jpg" | "image/gif" | "image/webp" | "image/svg+xml"
    )
}

fn candidates(set: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut rest = set;
    loop {
        rest =
            rest.trim_start_matches(|letter: char| letter.is_ascii_whitespace() || letter == ',');
        if rest.is_empty() {
            return found;
        }
        let end = rest
            .find(|letter: char| letter.is_ascii_whitespace())
            .unwrap_or(rest.len());
        let (address, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
        if let Some(address) = address.strip_suffix(',') {
            found.push((address.trim_end_matches(','), ""));
            rest = after;
            continue;
        }
        let (detail, after) = after.split_once(',').unwrap_or((after, ""));
        found.push((address, detail.trim()));
        rest = after;
    }
}

fn sizes(drawn: &Drawn) -> BTreeMap<NodeId, Container> {
    let mut found = BTreeMap::new();
    let mut open = alloc::vec![&*drawn.root];
    while let Some(fragment) = open.pop() {
        let held = &drawn.tree.boxes[fragment.id];
        let shape = &held.style.shape;
        if let (Some(source), None, Piece::Box) = (held.source, held.pseudo, &fragment.piece)
            && shape.container_kind != ContainerKind::Normal
        {
            let edges = |one: usize, two: usize| {
                fragment.border[one]
                    + fragment.border[two]
                    + fragment.padding[one]
                    + fragment.padding[two]
            };
            let is_size = shape.container_kind == ContainerKind::Size;
            found.insert(
                source,
                Container {
                    size: (
                        Some(fragment.size.0 - edges(1, 3)),
                        is_size.then(|| fragment.size.1 - edges(0, 2)),
                    ),
                    names: Rc::clone(&shape.container_name),
                    custom: Rc::clone(&held.style.custom),
                },
            );
        }
        open.extend(fragment.children.iter().map(|child| &*child.fragment));
    }
    found
}

#[must_use]
pub fn data_of(data: &str) -> Option<Vec<u8>> {
    let (kind, body) = data.split_once(',')?;
    let plain = percents(body);
    if !kind.trim_end().to_ascii_lowercase().ends_with("base64") {
        return Some(plain);
    }
    let mut out = Vec::new();
    let (mut held, mut bits) = (0_u32, 0);
    for byte in plain {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits).to_le_bytes()[0]);
        }
    }
    Some(out)
}

fn percents(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while let Some(byte) = bytes.get(index) {
        let digit = |place: usize| {
            let digit = char::from(*bytes.get(place)?).to_digit(16)?;
            u8::try_from(digit).ok()
        };
        if *byte == b'%'
            && let (Some(high), Some(low)) = (digit(index + 1), digit(index + 2))
        {
            out.push(high * 16 + low);
            index += 3;
            continue;
        }
        out.push(*byte);
        index += 1;
    }
    out
}
