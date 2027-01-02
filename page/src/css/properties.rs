use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;

use choscormobile_ui::Rgba;

use super::color::Color;
#[cfg_attr(not(test), expect(clippy::wildcard_imports))]
use super::kinds::*;
use super::tokens::Cursor;
use super::values::{self, Amount, Extent, Length, extent};

macro_rules! properties {
    ($(
        $group:ident $slot:ident $inherits:literal {
            $($variant:ident $field:ident $name:literal: $kind:ty = $initial:expr, $read:expr;)*
        }
    )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Property { $($($variant,)*)* }

        #[derive(Clone, Debug)]
        pub enum Declared { $($($variant($kind),)*)* }

        $(
            #[derive(Clone, Debug, PartialEq)]
            pub struct $group { $(pub $field: <$kind as Resolve>::Out,)* }
        )*

        #[derive(Clone, Debug, PartialEq)]
        pub struct Style {
            $(pub $slot: Rc<$group>,)*
            pub custom: Rc<BTreeMap<Rc<str>, Rc<str>>>,
        }

        impl Property {
            pub const ALL: &'static [Self] = &[$($(Self::$variant,)*)*];

            #[must_use]
            pub fn longhand(name: &str) -> Option<Self> {
                Some(match name {
                    $($($name => Self::$variant,)*)*
                    _ => return None,
                })
            }

            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $($(Self::$variant => $name,)*)*
                }
            }

            #[must_use]
            pub const fn inherits(self) -> bool {
                match self {
                    $($(Self::$variant => $inherits,)*)*
                }
            }

            pub fn read(self, cursor: &mut Cursor<'_>) -> Option<Declared> {
                cursor.attempt(|cursor| match self {
                    $($(Self::$variant => ($read)(cursor).map(Declared::$variant),)*)*
                })
            }

            #[must_use]
            pub fn said(self, style: &Style) -> String {
                match self {
                    $($(Self::$variant => <$kind as Resolve>::said(&style.$slot.$field),)*)*
                }
            }

            pub fn copy(self, style: &mut Style, from: &Style) {
                match self {
                    $($(Self::$variant => {
                        if style.$slot.$field != from.$slot.$field {
                            Rc::make_mut(&mut style.$slot).$field = from.$slot.$field.clone();
                        }
                    })*)*
                }
            }
        }

        impl Declared {
            #[must_use]
            pub const fn property(&self) -> Property {
                match self {
                    $($(Self::$variant(_) => Property::$variant,)*)*
                }
            }

            pub fn apply(&self, style: &mut Style, context: &Context<'_>) {
                match self {
                    $($(Self::$variant(value) => {
                        let value = Resolve::resolve(value, context);
                        if style.$slot.$field != value {
                            Rc::make_mut(&mut style.$slot).$field = value;
                        }
                    })*)*
                }
            }
        }

        impl Style {
            #[must_use]
            pub fn initial() -> Self {
                Self {
                    $($slot: Rc::new($group { $($field: $initial,)* }),)*
                    custom: Rc::new(BTreeMap::new()),
                }
            }

            #[must_use]
            pub fn child(&self, initial: &Self) -> Self {
                Self {
                    $($slot: Rc::clone(if $inherits { &self.$slot } else { &initial.$slot }),)*
                    custom: Rc::clone(&self.custom),
                }
            }
        }
    };
}

const BLACK: Rgba = Rgba::from_hex(0xFF00_0000);
const HALF: Length = Length::Line(0.0, 50.0);
const FULL: f32 = 1.0;
type Sides = (Amount, Amount);
type Images = Rc<[Image<Color, Amount>]>;

properties! {
    Text text true {
        Color color "color": Color = BLACK, Color::read;
        FontSize font_size "font-size": FontSize = 16.0, font_size;
        FontFamily font_family "font-family": Names = Rc::from([]), families;
        FontWeight font_weight "font-weight": FontWeight = 400.0, font_weight;
        FontStyle font_style "font-style": FontStyle = FontStyle::Normal, font_style;
        Capitals capitals "font-variant-caps": Capitals = Capitals::Normal, Capitals::read;
        LineHeight line_height "line-height": LineHeight<Amount> = LineHeight::Normal, line_height;
        LetterSpacing letter_spacing "letter-spacing": Distance = 0.0, distance;
        WordSpacing word_spacing "word-spacing": Distance = 0.0, distance;
        TextAlign text_align "text-align": TextAlign = TextAlign::Start, TextAlign::read;
        TextIndent text_indent "text-indent": Amount = Length::ZERO, Amount::length_or_share;
        TextTransform text_transform "text-transform": TextCase = TextCase::None, TextCase::read;
        SpaceCollapse space_collapse "white-space-collapse": SpaceCollapse = SpaceCollapse::Collapse, SpaceCollapse::read;
        WrapMode wrap_mode "text-wrap-mode": WrapMode = WrapMode::Wrap, WrapMode::read;
        WrapStyle wrap_style "text-wrap-style": WrapStyle = WrapStyle::Auto, WrapStyle::read;
        WordBreak word_break "word-break": WordBreak = WordBreak::Normal, WordBreak::read;
        OverflowWrap overflow_wrap "overflow-wrap": OverflowWrap = OverflowWrap::Normal, OverflowWrap::read;
        Hyphens hyphens "hyphens": Hyphens = Hyphens::Manual, Hyphens::read;
        TabSize tab_size "tab-size": LineHeight<Amount> = LineHeight::Times(8.0), tab_size;
        Direction direction "direction": Direction = Direction::LeftToRight, Direction::read;
        Visibility visibility "visibility": Visibility = Visibility::Visible, Visibility::read;
        ListType list_type "list-style-type": Counting = Counting::Disc, counting;
        ListPlace list_place "list-style-position": ListPlace = ListPlace::Outside, ListPlace::read;
        ListImage list_image "list-style-image": Image<Color, Amount> = Image::None, image;
        TextShadow text_shadow "text-shadow": Rc<[Shadow<Color, Amount>]> = Rc::from([]), several_or_none(shadow);
        Pointer pointer "cursor": Word = Word("auto"), pointer;
        PrintAdjust print_adjust "print-color-adjust": Word = Word("economy"), word_of(&["economy", "exact"]);
        ForcedAdjust forced_adjust "forced-color-adjust": Word = Word("auto"), word_of(&["auto", "none", "preserve-parent-color"]);
        SizeAdjust size_adjust "text-size-adjust": Word = Word("auto"), size_adjust;
        PointerEvents pointer_events "pointer-events": PointerEvents = PointerEvents::Auto, PointerEvents::read;
        UserSelect user_select "user-select": UserSelect = UserSelect::Auto, UserSelect::read;
        ColorScheme schemes "color-scheme": Schemes = Schemes::default(), schemes;
        AccentColor accent "accent-color": Option<Color> = None, or_word("auto", Color::read);
        CaretColor caret "caret-color": Option<Color> = None, or_word("auto", Color::read);
        BorderCollapse border_collapse "border-collapse": BorderCollapse = BorderCollapse::Separate, BorderCollapse::read;
        BorderSpacing border_spacing "border-spacing": (Distance, Distance) = (0.0, 0.0), pair_of_lengths;
        CaptionSide caption_side "caption-side": CaptionSide = CaptionSide::Top, CaptionSide::read;
        EmptyCells empty_cells "empty-cells": EmptyCells = EmptyCells::Show, EmptyCells::read;
        Quotes quotes "quotes": Option<Names> = None, quotes;
        ImageRendering image_rendering "image-rendering": ImageRendering = ImageRendering::Auto, ImageRendering::read;
        UnderlineOffset underline_offset "text-underline-offset": Option<Distance> = None, thickness;
        TextFill text_fill "-webkit-text-fill-color": Option<Color> = None, or_word("currentcolor", Color::read);
        Fill fill "fill": Paint<Color> = Paint::Color(BLACK), paint;
        Stroke stroke "stroke": Paint<Color> = Paint::None, paint;
        StrokeWidth stroke_width "stroke-width": Amount = Length::Line(1.0, 0.0), svg_length;
        FillRule fill_rule "fill-rule": FillRule = FillRule::NonZero, FillRule::read;
        ClipRule clip_rule "clip-rule": FillRule = FillRule::NonZero, FillRule::read;
        FillOpacity fill_opacity "fill-opacity": f32 = FULL, share;
        StrokeOpacity stroke_opacity "stroke-opacity": f32 = FULL, share;
        StrokeCap stroke_cap "stroke-linecap": LineCap = LineCap::Butt, LineCap::read;
        StrokeJoin stroke_join "stroke-linejoin": LineJoin = LineJoin::Miter, LineJoin::read;
        StrokeMiter stroke_miter "stroke-miterlimit": f32 = 4.0, positive;
        StrokeDashes stroke_dashes "stroke-dasharray": Rc<[Amount]> = Rc::from([]), several(svg_length);
        StrokeShift stroke_shift "stroke-dashoffset": Amount = Length::ZERO, svg_length;
        TextAnchor text_anchor "text-anchor": TextAnchor = TextAnchor::Start, TextAnchor::read;
    }
    Shape shape false {
        Display display "display": Display = Display::Inline, Display::read;
        Position position "position": Position = Position::Static, Position::read;
        Float float "float": Float = Float::None, Float::read;
        Clear clear "clear": Clear = Clear::None, Clear::read;
        BoxSizing box_sizing "box-sizing": BoxSizing = BoxSizing::Content, BoxSizing::read;
        Width width "width": Extent<Amount> = Extent::Auto, extent;
        Height height "height": Extent<Amount> = Extent::Auto, extent;
        MinWidth min_width "min-width": Extent<Amount> = Extent::Auto, extent;
        MinHeight min_height "min-height": Extent<Amount> = Extent::Auto, extent;
        MaxWidth max_width "max-width": Extent<Amount> = Extent::None, extent;
        MaxHeight max_height "max-height": Extent<Amount> = Extent::None, extent;
        MarginTop margin_top "margin-top": Option<Amount> = Some(Length::ZERO), or_word("auto", Amount::length_or_share);
        MarginRight margin_right "margin-right": Option<Amount> = Some(Length::ZERO), or_word("auto", Amount::length_or_share);
        MarginBottom margin_bottom "margin-bottom": Option<Amount> = Some(Length::ZERO), or_word("auto", Amount::length_or_share);
        MarginLeft margin_left "margin-left": Option<Amount> = Some(Length::ZERO), or_word("auto", Amount::length_or_share);
        PaddingTop padding_top "padding-top": Amount = Length::ZERO, not_negative;
        PaddingRight padding_right "padding-right": Amount = Length::ZERO, not_negative;
        PaddingBottom padding_bottom "padding-bottom": Amount = Length::ZERO, not_negative;
        PaddingLeft padding_left "padding-left": Amount = Length::ZERO, not_negative;
        BorderTopWidth border_top_width "border-top-width": LineWidth = 3.0, line_width;
        BorderRightWidth border_right_width "border-right-width": LineWidth = 3.0, line_width;
        BorderBottomWidth border_bottom_width "border-bottom-width": LineWidth = 3.0, line_width;
        BorderLeftWidth border_left_width "border-left-width": LineWidth = 3.0, line_width;
        BorderTopStyle border_top_style "border-top-style": LineStyle = LineStyle::None, LineStyle::read;
        BorderRightStyle border_right_style "border-right-style": LineStyle = LineStyle::None, LineStyle::read;
        BorderBottomStyle border_bottom_style "border-bottom-style": LineStyle = LineStyle::None, LineStyle::read;
        BorderLeftStyle border_left_style "border-left-style": LineStyle = LineStyle::None, LineStyle::read;
        Top top "top": Option<Amount> = None, or_word("auto", Amount::length_or_share);
        Right right "right": Option<Amount> = None, or_word("auto", Amount::length_or_share);
        Bottom bottom "bottom": Option<Amount> = None, or_word("auto", Amount::length_or_share);
        Left left "left": Option<Amount> = None, or_word("auto", Amount::length_or_share);
        ZIndex z_index "z-index": Option<i32> = None, whole_or_auto;
        OverflowX overflow_x "overflow-x": Overflow = Overflow::Visible, Overflow::read;
        OverflowY overflow_y "overflow-y": Overflow = Overflow::Visible, Overflow::read;
        VerticalAlign vertical_align "vertical-align": VerticalAlign<Amount> = VerticalAlign::Baseline, vertical_align;
        AspectRatio ratio "aspect-ratio": Ratio = Ratio { is_auto: true, value: None }, ratio;
        FlexDirection flex_direction "flex-direction": FlexDirection = FlexDirection::Row, FlexDirection::read;
        FlexWrap flex_wrap "flex-wrap": FlexWrap = FlexWrap::None, FlexWrap::read;
        FlexGrow flex_grow "flex-grow": f32 = 0.0, positive;
        FlexShrink flex_shrink "flex-shrink": f32 = 1.0, positive;
        FlexBasis flex_basis "flex-basis": Extent<Amount> = Extent::Auto, flex_basis;
        Order order "order": i32 = 0, values::whole;
        AlignContent align_content "align-content": Align = Align::Normal, Align::read;
        AlignItems align_items "align-items": Align = Align::Normal, Align::read;
        AlignSelf align_self "align-self": Align = Align::Auto, Align::read;
        JustifyContent justify_content "justify-content": Align = Align::Normal, Align::read;
        JustifyItems justify_items "justify-items": Align = Align::Normal, Align::read;
        JustifySelf justify_self "justify-self": Align = Align::Auto, Align::read;
        RowGap row_gap "row-gap": Amount = Length::ZERO, gap;
        ColumnGap column_gap "column-gap": Option<Amount> = None, or_word("normal", not_negative);
        TableLayout table_layout "table-layout": TableLayout = TableLayout::Auto, TableLayout::read;
        UnicodeBidi bidi "unicode-bidi": Bidi = Bidi::Normal, Bidi::read;
        Contents contents "content": Contents = Contents::Normal, contents;
        CounterReset counter_reset "counter-reset": Counters = Rc::from([]), counters(0);
        CounterIncrement counter_increment "counter-increment": Counters = Rc::from([]), counters(1);
        CounterSet counter_set "counter-set": Counters = Rc::from([]), counters(0);
        LineClamp line_clamp "-webkit-line-clamp": Option<i32> = None, clamp_lines;
        BoxOrient box_orient "-webkit-box-orient": BoxOrient = BoxOrient::Across, BoxOrient::read;
        ColumnCount column_count "column-count": Option<i32> = None, whole_or_auto;
        ColumnWidth column_width "column-width": Option<Amount> = None, or_word("auto", not_negative);
        Contain contain "contain": Contain = Contain::default(), contain;
        ContainerKind container_kind "container-type": ContainerKind = ContainerKind::Normal, ContainerKind::read;
        ContainerName container_name "container-name": Names = Rc::from([]), names;
    }
    Grid grid false {
        GridColumns columns "grid-template-columns": Rc<[TrackEntry<Amount>]> = Rc::from([]), tracks;
        GridRows rows "grid-template-rows": Rc<[TrackEntry<Amount>]> = Rc::from([]), tracks;
        GridAreas areas "grid-template-areas": Areas = Rc::from([]), areas;
        GridAutoColumns auto_columns "grid-auto-columns": Rc<[Track<Amount>]> = Rc::from([]), auto_tracks;
        GridAutoRows auto_rows "grid-auto-rows": Rc<[Track<Amount>]> = Rc::from([]), auto_tracks;
        GridFlow flow "grid-auto-flow": GridFlow = GridFlow { by_column: false, is_dense: false }, grid_flow;
        GridColumnStart column_start "grid-column-start": GridLine = GridLine::default(), grid_line;
        GridColumnEnd column_end "grid-column-end": GridLine = GridLine::default(), grid_line;
        GridRowStart row_start "grid-row-start": GridLine = GridLine::default(), grid_line;
        GridRowEnd row_end "grid-row-end": GridLine = GridLine::default(), grid_line;
    }
    Paints paint false {
        BackgroundColor background_color "background-color": Color = Rgba::CLEAR, Color::read;
        BackgroundImage background_image "background-image": Images = Rc::from([Image::None]), list(image);
        BackgroundX background_x "background-position-x": Rc<[Amount]> = Rc::from([Length::ZERO]), list(place_across);
        BackgroundY background_y "background-position-y": Rc<[Amount]> = Rc::from([Length::ZERO]), list(place_down);
        BackgroundSize background_size "background-size": Rc<[ImageSize<Amount>]> = Rc::from([ImageSize::Fixed(None, None)]), list(image_size);
        BackgroundRepeat background_repeat "background-repeat": Rc<[(Repeating, Repeating)]> = Rc::from([(Repeating::Repeat, Repeating::Repeat)]), list(repeating);
        BackgroundAttachment background_attachment "background-attachment": Rc<[Attachment]> = Rc::from([Attachment::Scroll]), list(Attachment::read);
        BackgroundOrigin background_origin "background-origin": Rc<[BoxPart]> = Rc::from([BoxPart::Padding]), list(BoxPart::read);
        BackgroundClip background_clip "background-clip": Rc<[BoxPart]> = Rc::from([BoxPart::Border]), list(BoxPart::read);
        BackgroundBlend background_blend "background-blend-mode": Rc<[Blend]> = Rc::from([Blend::Normal]), list(Blend::read);
        BorderTopColor border_top_color "border-top-color": Option<Color> = None, or_word("currentcolor", Color::read);
        BorderRightColor border_right_color "border-right-color": Option<Color> = None, or_word("currentcolor", Color::read);
        BorderBottomColor border_bottom_color "border-bottom-color": Option<Color> = None, or_word("currentcolor", Color::read);
        BorderLeftColor border_left_color "border-left-color": Option<Color> = None, or_word("currentcolor", Color::read);
        TopLeftRadius top_left_radius "border-top-left-radius": Sides = (Length::ZERO, Length::ZERO), radius;
        TopRightRadius top_right_radius "border-top-right-radius": Sides = (Length::ZERO, Length::ZERO), radius;
        BottomRightRadius bottom_right_radius "border-bottom-right-radius": Sides = (Length::ZERO, Length::ZERO), radius;
        BottomLeftRadius bottom_left_radius "border-bottom-left-radius": Sides = (Length::ZERO, Length::ZERO), radius;
        BoxShadow box_shadow "box-shadow": Rc<[Shadow<Color, Amount>]> = Rc::from([]), several_or_none(shadow);
        Opacity opacity "opacity": f32 = FULL, share;
        OutlineWidth outline_width "outline-width": LineWidth = 3.0, line_width;
        OutlineStyle outline_style "outline-style": LineStyle = LineStyle::None, outline_style;
        OutlineColor outline_color "outline-color": Option<Color> = None, outline_color;
        OutlineOffset outline_offset "outline-offset": Distance = 0.0, distance;
        DecorationLine decoration_line "text-decoration-line": Decoration = Decoration::default(), decoration;
        DecorationStyle decoration_style "text-decoration-style": DecorationStyle = DecorationStyle::Solid, DecorationStyle::read;
        DecorationColor decoration_color "text-decoration-color": Option<Color> = None, or_word("currentcolor", Color::read);
        DecorationThickness decoration_thickness "text-decoration-thickness": Option<Distance> = None, thickness;
        TextOverflow text_overflow "text-overflow": TextOverflow = TextOverflow::Clip, TextOverflow::read;
        ObjectFit object_fit "object-fit": ObjectFit = ObjectFit::Fill, ObjectFit::read;
        ObjectPosition object_position "object-position": Sides = (HALF, HALF), place;
        Appearance appearance "appearance": Appearance = Appearance::None, Appearance::read;
        StopColor stop_color "stop-color": Color = BLACK, Color::read;
        StopOpacity stop_opacity "stop-opacity": f32 = FULL, share;
    }
    Effects effects false {
        Transform transform "transform": Rc<[Transform<Amount>]> = Rc::from([]), several(transform);
        TransformOrigin transform_origin "transform-origin": Sides = (HALF, HALF), origin;
        Translate translate "translate": Option<(Amount, Amount)> = None, translate;
        Rotate rotate "rotate": f32 = 0.0, rotate;
        Scaling scale "scale": Option<(f32, f32)> = None, scaling;
        Filter filter "filter": Rc<[Filter<Color, Amount>]> = Rc::from([]), several(filter);
        BackdropFilter backdrop "backdrop-filter": Rc<[Filter<Color, Amount>]> = Rc::from([]), several(filter);
        ClipPath clip_path "clip-path": ClipPath<Amount> = ClipPath::None, clip_path;
        MaskImage mask_image "mask-image": Images = Rc::from([]), list(image);
        MaskSize mask_size "mask-size": Rc<[ImageSize<Amount>]> = Rc::from([ImageSize::Fixed(None, None)]), list(image_size);
        MaskRepeat mask_repeat "mask-repeat": Rc<[(Repeating, Repeating)]> = Rc::from([(Repeating::Repeat, Repeating::Repeat)]), list(repeating);
        MaskPosition mask_position "mask-position": Rc<[(Amount, Amount)]> = Rc::from([(Length::ZERO, Length::ZERO)]), list(place);
        MixBlend mix_blend "mix-blend-mode": Blend = Blend::Normal, Blend::read;
        Isolation isolation "isolation": Isolation = Isolation::Auto, Isolation::read;
        Backface backface "backface-visibility": Backface = Backface::Visible, Backface::read;
        WillChange will_change "will-change": Names = Rc::from([]), names;
        ContentVisibility content_visibility "content-visibility": ContentVisibility = ContentVisibility::Visible, ContentVisibility::read;
        OverscrollX overscroll_x "overscroll-behavior-x": Overscroll = Overscroll::Auto, Overscroll::read;
        OverscrollY overscroll_y "overscroll-behavior-y": Overscroll = Overscroll::Auto, Overscroll::read;
        ScrollBehavior scroll_behavior "scroll-behavior": ScrollBehavior = ScrollBehavior::Auto, ScrollBehavior::read;
        ScrollbarGutter scrollbar_gutter "scrollbar-gutter": Word = Word("auto"), scrollbar_gutter;
        OverflowAnchor overflow_anchor "overflow-anchor": Word = Word("auto"), word_of(&["auto", "none"]);
        TouchAction touch_action "touch-action": Panning = Panning::ALL, Panning::read;
        ScrollbarWidth scrollbar_width "scrollbar-width": ScrollbarWidth = ScrollbarWidth::Auto, ScrollbarWidth::read;
        Resizing resize "resize": Resizing = Resizing::None, Resizing::read;
        TransitionProperty transition_property "transition-property": Names = Rc::from([Rc::from("all")]), names;
        TransitionDuration transition_duration "transition-duration": Rc<[f32]> = Rc::from([0.0]), list(duration);
        TransitionDelay transition_delay "transition-delay": Rc<[f32]> = Rc::from([0.0]), list(values::time);
        TransitionTiming transition_timing "transition-timing-function": Rc<[Easing]> = Rc::from([EASE]), list(easing);
        AnimationName animation_name "animation-name": Rc<[Option<Rc<str>>]> = Rc::from([None]), list(animation_name);
        AnimationDuration animation_duration "animation-duration": Rc<[f32]> = Rc::from([0.0]), list(duration);
        AnimationDelay animation_delay "animation-delay": Rc<[f32]> = Rc::from([0.0]), list(values::time);
        AnimationTiming animation_timing "animation-timing-function": Rc<[Easing]> = Rc::from([EASE]), list(easing);
        AnimationCount animation_count "animation-iteration-count": Rc<[f32]> = Rc::from([1.0]), list(repeat_count);
        AnimationDirection animation_direction "animation-direction": Rc<[PlayDirection]> = Rc::from([PlayDirection::Normal]), list(PlayDirection::read);
        AnimationFill animation_fill "animation-fill-mode": Rc<[FillMode]> = Rc::from([FillMode::None]), list(FillMode::read);
        AnimationState animation_state "animation-play-state": Rc<[PlayState]> = Rc::from([PlayState::Running]), list(PlayState::read);
    }
}

const EASE: Easing = Easing::Curve([0.25, 0.1, 0.25, 1.0]);

fn duration(cursor: &mut Cursor<'_>) -> Option<f32> {
    if cursor.eat_word("auto") {
        return Some(0.0);
    }
    values::time(cursor).filter(|time| *time >= 0.0)
}

fn flex_basis(cursor: &mut Cursor<'_>) -> Option<Extent<Amount>> {
    if cursor.eat_word("content") {
        return Some(Extent::MaxContent);
    }
    extent(cursor)
}

fn outline_style(cursor: &mut Cursor<'_>) -> Option<LineStyle> {
    if cursor.eat_word("auto") {
        return Some(LineStyle::Solid);
    }
    LineStyle::read(cursor)
}

#[expect(clippy::option_option)]
fn outline_color(cursor: &mut Cursor<'_>) -> Option<Option<Color>> {
    if cursor.eat_word("auto") || cursor.eat_word("invert") {
        return Some(None);
    }
    or_word("currentcolor", Color::read)(cursor)
}
