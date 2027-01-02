use alloc::rc::Rc;

use super::{Origin, Worn};
use crate::css::sheet::Sheet;

const PLAIN: &str = r#"
html, body, address, article, aside, blockquote, center, dialog, dd, details, dir, div, dl, dt,
fieldset, figcaption, figure, footer, form, h1, h2, h3, h4, h5, h6, header, hgroup, hr, legend,
listing, main, menu, nav, ol, optgroup, option, p, plaintext, pre, search, section, summary, ul,
xmp { display: block }
area, base, basefont, datalist, head, link, meta, noembed, noframes, param, rp, script, style,
template, title, source, track, [hidden]:not([hidden=until-found i]), input[type=hidden i],
dialog:not([open]), audio:not([controls]) { display: none }
@media (scripting: enabled) { noscript { display: none } }
input[type=hidden i] { display: none !important }
embed[hidden] { display: inline; height: 0; width: 0 }
slot { display: contents }
body { margin: 8px }
p, dl, blockquote, figure, pre, listing, plaintext, xmp, menu, ol, ul, dir { margin-block: 1em }
blockquote, figure { margin-inline: 40px }
address, cite, dfn, em, i, var { font-style: italic }
b, strong, th { font-weight: bolder }
pre, listing, plaintext, xmp { white-space: pre }
pre, listing, plaintext, xmp, code, kbd, samp, tt { font-family: monospace; font-size: .8125em }
pre code, pre kbd, pre samp, pre tt, code code, code kbd, kbd kbd { font-size: 1em }
big { font-size: larger }
small, sub, sup { font-size: smaller }
sub { vertical-align: sub }
sup { vertical-align: super }
sub, sup { line-height: normal }
mark { background: Mark; color: MarkText }
abbr[title], acronym[title] { text-decoration: dotted underline }
ins, u { text-decoration: underline }
del, s, strike { text-decoration: line-through }
nobr { white-space: nowrap }
nobr wbr { white-space: normal }
q::before { content: open-quote }
q::after { content: close-quote }
center { text-align: -webkit-center }
bdi, output, [dir=auto i] { unicode-bidi: isolate }
bdo, bdo[dir] { unicode-bidi: isolate-override }
h1 { margin-block: .67em; font-size: 2em; font-weight: bold }
h2 { margin-block: .83em; font-size: 1.5em; font-weight: bold }
h3 { margin-block: 1em; font-size: 1.17em; font-weight: bold }
h4 { margin-block: 1.33em; font-weight: bold }
h5 { margin-block: 1.67em; font-size: .83em; font-weight: bold }
h6 { margin-block: 2.33em; font-size: .67em; font-weight: bold }
dd { margin-inline-start: 40px }
menu, ol, ul, dir { padding-inline-start: 40px }
:is(menu, ol, ul, dir, dl) :is(menu, ol, ul, dir, dl) { margin-block: 0 }
menu, ul, dir { list-style-type: disc }
ol { list-style-type: decimal }
:is(menu, ol, ul, dir) :is(menu, ul, dir) { list-style-type: circle }
:is(menu, ol, ul, dir) :is(menu, ol, ul, dir) :is(menu, ul, dir) { list-style-type: square }
li { display: list-item; text-align: match-parent }
menu, ol, ul, dir { counter-reset: list-item }
li { counter-increment: list-item }
:link { color: LinkText; text-decoration: underline; cursor: pointer }
:link:active { color: ActiveText }
:focus-visible { outline: auto 2px AccentColor }
table { display: table; box-sizing: border-box; border-spacing: 2px; border-collapse: separate;
text-indent: initial }
caption { display: table-caption; text-align: center }
colgroup, colgroup[hidden] { display: table-column-group }
col, col[hidden] { display: table-column }
thead, thead[hidden] { display: table-header-group; vertical-align: middle }
tbody, tbody[hidden] { display: table-row-group; vertical-align: middle }
tfoot, tfoot[hidden] { display: table-footer-group; vertical-align: middle }
tr, tr[hidden] { display: table-row; vertical-align: inherit }
td, th { display: table-cell; vertical-align: inherit; padding: 1px }
th { text-align: -webkit-center }
table[rules], table[rules] > tr > :is(td, th) { border-collapse: collapse }
input, select, button, textarea { display: inline-block; letter-spacing: initial;
word-spacing: initial; line-height: initial; text-transform: initial; text-indent: initial;
text-shadow: initial; appearance: auto; font: 400 13.3333px sans-serif; color: FieldText;
margin: 0 }
input, select, textarea { text-align: initial; background-color: Field; border: 2px inset
ButtonBorder; padding: 1px 2px }
input { width: 20ch }
input:is([type=checkbox i], [type=radio i]) { width: 13px; height: 13px; margin: 3px 3px 3px 4px;
padding: 0; border: initial; background: initial; box-sizing: border-box }
input[type=radio i] { margin-inline: 5px 3px; margin-bottom: 0 }
input[type=range i] { width: 129px; height: 16px; border: initial; padding: 0;
background: initial; margin: 2px }
input[type=color i] { width: 50px; height: 27px }
input[type=file i] { width: auto; border: initial; background: initial }
input[type=image i] { width: auto; border: initial; background: initial; padding: 0;
cursor: pointer }
input:is([type=reset i], [type=button i], [type=submit i]), button { text-align: center;
width: auto; background-color: ButtonFace; color: ButtonText; border: 2px outset ButtonBorder;
padding: 1px 6px; box-sizing: border-box }
select { box-sizing: border-box; border-width: 1px; border-style: solid; padding: 0 16px 0 4px;
white-space: pre }
textarea { white-space: pre-wrap; overflow: auto; overflow-wrap: break-word;
font-family: monospace; border: 1px solid ButtonBorder; padding: 2px; width: 20em; height: 2lh;
resize: both }
input:is([type=reset i], [type=button i], [type=submit i]):disabled, button:disabled,
input:disabled, textarea:disabled, select:disabled { color: GrayText }
input, button, textarea { overflow: clip }
button { overflow: visible }
::placeholder { color: GrayText; opacity: 1; white-space: inherit }
fieldset { margin-inline: 2px; border: 2px groove ButtonBorder; padding: .35em .75em .625em;
min-inline-size: min-content }
legend { padding-inline: 2px }
optgroup { font-weight: bolder }
option { white-space: nowrap; min-height: 1.2em }
progress { appearance: auto; display: inline-block; height: 1em; width: 10em;
vertical-align: -.2em }
meter { appearance: auto; display: inline-block; height: 1em; width: 5em; vertical-align: -.2em }
details > summary:first-of-type { display: list-item; counter-increment: list-item 0;
list-style: disclosure-closed inside }
details[open] > summary:first-of-type { list-style-type: disclosure-open }
details:not([open]) > :not(summary:first-of-type) { display: none }
dialog { position: absolute; inset-inline: 0; width: fit-content; height: fit-content;
margin: auto; border: solid; padding: 1em; background: Canvas; color: CanvasText }
dialog:modal { position: fixed; overflow: auto; inset-block: 0;
max-width: calc(100% - 6px - 2em); max-height: calc(100% - 6px - 2em) }
dialog::backdrop { background: rgba(0, 0, 0, .1) }
[popover]:not(:popover-open, dialog[open]) { display: none }
hr { color: gray; border: 1px inset; margin: .5em auto; overflow: hidden }
img, video, canvas, iframe, embed, object, audio { display: inline-block }
iframe { border: 2px inset; width: 300px; height: 150px }
video { object-fit: contain }
img:is([sizes="auto" i], [sizes^="auto," i]) { contain: size }
ruby, rt { display: inline }
rt { font-size: 50% }
svg:not(:root), symbol { overflow: hidden }
svg { display: inline-block }
svg:root { width: 100%; height: 100% }
marquee { display: inline-block; text-align: initial; overflow: hidden }
"#;

#[must_use]
pub fn plain_sheet() -> Worn {
    Worn {
        origin: Origin::Browser,
        sheet: Rc::new(Sheet::read(PLAIN)),
        media: Rc::from(""),
        layer: None,
    }
}
