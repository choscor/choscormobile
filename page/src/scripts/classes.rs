use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::object::Kind;
use choscormobile_script::{Call, Done, Engine, Known, Native, class};

use super::{
    boards, bytes, collections, copies, customs, documents, elements, events, fields, forms, links,
    loads, nodes, observers, pairs, places, reflected, rules, searches, secrets, shadows, streams,
    styles, text, timings, watchers, window, world,
};
use crate::dom::{Content, Document, NodeId, Space};

pub struct Class {
    pub native: Native,
    pub parent: Option<Sort>,
    pub tags: &'static str,
    pub details: &'static str,
    pub statics: &'static [Native],
    pub methods: &'static [&'static [Native]],
}

macro_rules! classes {
    ($($name:ident $(< $parent:ident)? $tags:literal $details:literal
        $statics:expr, [$($methods:expr),*];)*) => {
        #[expect(clippy::upper_case_acronyms)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Sort { $($name,)* }

        pub const ALL: &[Sort] = &[$(Sort::$name,)*];

        static CLASSES: &[Class] = &[$(Class {
            native: class(stringify!($name), 0, make),
            parent: classes!(@parent $($parent)?),
            tags: $tags,
            details: $details,
            statics: $statics,
            methods: &[$($methods),*],
        },)*];
    };
    (@parent) => { None };
    (@parent $parent:ident) => { Some(Sort::$parent) };
}

classes! {
    EventTarget "" "" &[], [events::TARGET];
    Window < EventTarget "" "" &[], [window::WINDOW, loads::FETCH, copies::CLONE, boards::MAKERS];
    Node < EventTarget "" "ELEMENT_NODE:1 ATTRIBUTE_NODE:2 TEXT_NODE:3 CDATA_SECTION_NODE:4 ENTITY_REFERENCE_NODE:5 ENTITY_NODE:6 PROCESSING_INSTRUCTION_NODE:7 COMMENT_NODE:8 DOCUMENT_NODE:9 DOCUMENT_TYPE_NODE:10 DOCUMENT_FRAGMENT_NODE:11 NOTATION_NODE:12 DOCUMENT_POSITION_DISCONNECTED:1 DOCUMENT_POSITION_PRECEDING:2 DOCUMENT_POSITION_FOLLOWING:4 DOCUMENT_POSITION_CONTAINS:8 DOCUMENT_POSITION_CONTAINED_BY:16 DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC:32" &[], [nodes::NODE];
    Document < Node "" "" &[], [documents::DOCUMENT, nodes::PARENT, searches::MAKERS];
    HTMLDocument < Document "" "" &[], [];
    XMLDocument < Document "" "" &[], [];
    DocumentType < Node "" "" &[], [nodes::DOCTYPE, nodes::CHILD];
    DocumentFragment < Node "" "" &[], [nodes::PARENT, documents::BY_ID];
    ShadowRoot < DocumentFragment "" "" &[], [shadows::ROOT];
    CharacterData < Node "" "" &[], [text::DATA, nodes::CHILD];
    Text < CharacterData "" "" &[], [text::TEXT, shadows::SLOTTED];
    CDATASection < Text "" "" &[], [];
    Comment < CharacterData "" "" &[], [];
    ProcessingInstruction < CharacterData "" "" &[], [text::INSTRUCTION];
    Element < Node "" "id className=class slot ~role ~ariaLabel ~ariaHidden ~ariaExpanded ~ariaChecked ~ariaSelected ~ariaDisabled ~ariaCurrent ~ariaPressed ~ariaLive ~ariaModal ~ariaValueNow ~ariaValueMin ~ariaValueMax ~ariaValueText ~ariaHasPopup ~ariaInvalid ~ariaRequired ~ariaReadOnly ~ariaBusy ~ariaLevel ~ariaOrientation ~ariaDescription ~ariaRoleDescription ~ariaPosInSet ~ariaSetSize ~ariaSort ~ariaAtomic ~ariaAutoComplete ~ariaMultiLine ~ariaMultiSelectable ~ariaPlaceholder ~ariaKeyShortcuts ~ariaRelevant ~ariaColCount ~ariaColIndex ~ariaColSpan ~ariaRowCount ~ariaRowIndex ~ariaRowSpan" &[], [elements::ELEMENT, shadows::ELEMENT, shadows::SLOTTED, nodes::PARENT, nodes::CHILD, places::ELEMENT];
    HTMLElement < Element "" "title lang ?hidden ?inert ?autofocus accessKey nonce enterKeyHint inputMode autocapitalize ~popover" &[], [elements::HTML, places::HTML];
    SVGElement < Element "" "nonce ?autofocus" &[], [elements::SVG];
    MathMLElement < Element "" "nonce ?autofocus" &[], [elements::SVG];
    HTMLUnknownElement < HTMLElement "" "" &[], [];
    HTMLHtmlElement < HTMLElement "html" "version" &[], [];
    HTMLHeadElement < HTMLElement "head" "" &[], [];
    HTMLTitleElement < HTMLElement "title" "" &[], [elements::TEXT];
    HTMLBaseElement < HTMLElement "base" "@href target" &[], [];
    HTMLLinkElement < HTMLElement "link" "@href ~crossOrigin rel fetchPriority as media integrity hreflang type referrerPolicy ?disabled imageSrcset imageSizes charset rev target" &[], [elements::REL, styles::SHEET];
    HTMLMetaElement < HTMLElement "meta" "name httpEquiv=http-equiv content media scheme" &[], [];
    HTMLStyleElement < HTMLElement "style" "media type" &[], [styles::SHEET];
    HTMLBodyElement < HTMLElement "body" "text link vLink aLink bgColor background" &[], [];
    HTMLHeadingElement < HTMLElement "h1 h2 h3 h4 h5 h6" "align" &[], [];
    HTMLParagraphElement < HTMLElement "p" "align" &[], [];
    HTMLHRElement < HTMLElement "hr" "align color ?noShade size width" &[], [];
    HTMLPreElement < HTMLElement "pre listing xmp" "#width" &[], [];
    HTMLQuoteElement < HTMLElement "blockquote q" "@cite" &[], [];
    HTMLOListElement < HTMLElement "ol" "?reversed #start=start:1 type ?compact" &[], [];
    HTMLUListElement < HTMLElement "ul" "?compact type" &[], [];
    HTMLLIElement < HTMLElement "li" "#value type" &[], [];
    HTMLDListElement < HTMLElement "dl" "?compact" &[], [];
    HTMLDivElement < HTMLElement "div" "align" &[], [];
    HTMLSpanElement < HTMLElement "span" "" &[], [];
    HTMLBRElement < HTMLElement "br" "clear" &[], [];
    HTMLAnchorElement < HTMLElement "a" "@href target download ping rel hreflang type referrerPolicy coords charset name rev shape" &[], [elements::REL, elements::TEXT, window::LINK, window::LINK_PARTS];
    HTMLAreaElement < HTMLElement "area" "@href alt coords shape target download ping rel referrerPolicy ?noHref" &[], [elements::REL, window::LINK, window::LINK_PARTS];
    HTMLDataElement < HTMLElement "data" "value" &[], [];
    HTMLTimeElement < HTMLElement "time" "dateTime" &[], [];
    HTMLModElement < HTMLElement "ins del" "@cite dateTime" &[], [];
    HTMLPictureElement < HTMLElement "picture" "" &[], [];
    HTMLSourceElement < HTMLElement "source" "@src type srcset sizes media #width #height" &[], [];
    HTMLImageElement < HTMLElement "img" "alt @src srcset sizes ~crossOrigin useMap ?isMap referrerPolicy decoding loading fetchPriority name @lowsrc align #hspace #vspace @longDesc border" &[], [places::IMAGE];
    HTMLIFrameElement < HTMLElement "iframe" "@src srcdoc name allow ?allowFullscreen width height referrerPolicy loading align scrolling frameBorder" &[], [super::relatives::FRAME];
    HTMLEmbedElement < HTMLElement "embed" "@src type width height align name" &[], [];
    HTMLObjectElement < HTMLElement "object" "@data type name useMap width height align" &[], [];
    HTMLParamElement < HTMLElement "param" "name value type valueType" &[], [];
    HTMLMediaElement < HTMLElement "" "@src ~crossOrigin preload ?autoplay ?loop ?controls ?defaultMuted=muted ?playsInline" &[], [elements::MEDIA];
    HTMLVideoElement < HTMLMediaElement "video" "#width #height @poster" &[], [];
    HTMLAudioElement < HTMLMediaElement "audio" "" &[], [];
    HTMLTrackElement < HTMLElement "track" "kind @src srclang label ?default" &[], [];
    HTMLMapElement < HTMLElement "map" "name" &[], [];
    HTMLTableElement < HTMLElement "table" "align border frame rules summary width bgColor cellPadding cellSpacing" &[], [forms::TABLE];
    HTMLTableCaptionElement < HTMLElement "caption" "align" &[], [];
    HTMLTableColElement < HTMLElement "col colgroup" "#span=span:1 align ch=char chOff=charoff vAlign width" &[], [];
    HTMLTableSectionElement < HTMLElement "tbody thead tfoot" "align ch=char chOff=charoff vAlign" &[], [forms::SECTION];
    HTMLTableRowElement < HTMLElement "tr" "align ch=char chOff=charoff vAlign bgColor" &[], [forms::ROW];
    HTMLTableCellElement < HTMLElement "td th" "#colSpan=colspan:1 #rowSpan=rowspan:1 headers scope abbr align axis height width ch=char chOff=charoff ?noWrap vAlign bgColor" &[], [forms::CELL];
    HTMLFormElement < HTMLElement "form" "acceptCharset=accept-charset autocomplete name ?noValidate target rel" &[], [forms::FORM, elements::REL];
    HTMLLabelElement < HTMLElement "label" "htmlFor=for" &[], [forms::LABEL, forms::OWNED];
    HTMLInputElement < HTMLElement "input" "accept alt autocomplete ?defaultChecked=checked defaultValue=value dirName ?disabled formEnctype formMethod ?formNoValidate formTarget #height max #maxLength=maxlength:-1 min #minLength=minlength:-1 ?multiple name pattern placeholder ?readOnly ?required #size=size:20 @src step #width align useMap" &[], [forms::INPUT, forms::CONTROL, forms::OWNED, forms::SELECTION];
    HTMLButtonElement < HTMLElement "button" "?disabled formEnctype formMethod ?formNoValidate formTarget name value" &[], [forms::BUTTON, forms::CONTROL, forms::OWNED];
    HTMLSelectElement < HTMLElement "select" "autocomplete ?disabled ?multiple name ?required #size" &[], [forms::SELECT, forms::CONTROL, forms::OWNED];
    HTMLDataListElement < HTMLElement "datalist" "" &[], [forms::DATA_LIST];
    HTMLOptGroupElement < HTMLElement "optgroup" "?disabled label" &[], [];
    HTMLOptionElement < HTMLElement "option" "?disabled ?defaultSelected=selected" &[], [forms::OPTION];
    HTMLTextAreaElement < HTMLElement "textarea" "autocomplete #cols=cols:20 dirName ?disabled #maxLength=maxlength:-1 #minLength=minlength:-1 name placeholder ?readOnly ?required #rows=rows:2 wrap" &[], [forms::TEXT_AREA, forms::CONTROL, forms::OWNED, forms::SELECTION];
    HTMLOutputElement < HTMLElement "output" "name" &[], [forms::OUTPUT, forms::CONTROL, forms::OWNED];
    HTMLProgressElement < HTMLElement "progress" "" &[], [forms::PROGRESS];
    HTMLMeterElement < HTMLElement "meter" "" &[], [forms::METER];
    HTMLFieldSetElement < HTMLElement "fieldset" "?disabled name" &[], [forms::FIELD_SET, forms::CONTROL, forms::OWNED];
    HTMLLegendElement < HTMLElement "legend" "align" &[], [forms::OWNED];
    HTMLDetailsElement < HTMLElement "details" "?open name" &[], [];
    HTMLDialogElement < HTMLElement "dialog" "?open" &[], [elements::DIALOG];
    HTMLScriptElement < HTMLElement "script" "@src type ?noModule ?defer ~crossOrigin integrity referrerPolicy fetchPriority charset event htmlFor=for" elements::SCRIPT_KINDS, [elements::TEXT, elements::SCRIPT];
    HTMLTemplateElement < HTMLElement "template" "shadowRootMode=shadowrootmode ?shadowRootDelegatesFocus=shadowrootdelegatesfocus ?shadowRootClonable=shadowrootclonable ?shadowRootSerializable=shadowrootserializable shadowRootSlotAssignment=shadowrootslotassignment" &[], [elements::TEMPLATE];
    HTMLSlotElement < HTMLElement "slot" "name" &[], [shadows::SLOT];
    HTMLCanvasElement < HTMLElement "canvas" "" &[], [boards::SIDES, boards::CANVAS];
    OffscreenCanvas < EventTarget "" "" &[], [boards::SIDES, boards::CANVAS, boards::LOOSE_CANVAS];
    CanvasRenderingContext2D "" "" &[], [boards::PARTS, boards::CONTEXT, boards::TRACK];
    Path2D "" "" &[], [boards::TRACK, boards::MORE_TRACK];
    CanvasGradient "" "" &[], [boards::GRADIENT];
    CanvasPattern "" "" &[], [boards::PATTERN];
    TextMetrics "" "width:0 actualBoundingBoxLeft:0 actualBoundingBoxRight:0 fontBoundingBoxAscent:0 fontBoundingBoxDescent:0 actualBoundingBoxAscent:0 actualBoundingBoxDescent:0 emHeightAscent:0 emHeightDescent:0 hangingBaseline:0 alphabeticBaseline:0 ideographicBaseline:0" &[], [];
    ImageData "" "width:0 height:0 data:null colorSpace:text" &[], [];
    ImageBitmap "" "width:0 height:0" &[], [boards::BITMAP];
    DOMMatrixReadOnly "" "a:1 b:0 c:0 d:1 e:0 f:0 is2D" &[], [boards::MEMBERS, boards::MATRIX];
    DOMMatrix < DOMMatrixReadOnly "" "" &[], [boards::OPEN_MEMBERS, boards::MATRIX_SELF];
    DOMPointReadOnly "" "x:0 y:0 z:0 w:1" &[], [];
    DOMPoint < DOMPointReadOnly "" "" &[], [];
    HTMLDirectoryElement < HTMLElement "dir" "?compact" &[], [];
    HTMLFontElement < HTMLElement "font" "color face size" &[], [];
    HTMLFrameSetElement < HTMLElement "frameset" "cols rows" &[], [];
    HTMLFrameElement < HTMLElement "frame" "name scrolling @src frameBorder @longDesc ?noResize marginHeight marginWidth" &[], [];
    HTMLMarqueeElement < HTMLElement "marquee" "behavior bgColor direction height width" &[], [];
    HTMLMenuElement < HTMLElement "menu" "?compact" &[], [];
    Attr < Node "" "" &[], [elements::ATTRIBUTE];
    NamedNodeMap "" "" &[], [elements::ATTRIBUTES];
    NodeList "" "" &[], [collections::LIST];
    RadioNodeList < NodeList "" "" &[], [collections::RADIOS];
    HTMLCollection "" "" &[], [collections::COLLECTION];
    HTMLFormControlsCollection < HTMLCollection "" "" &[], [];
    HTMLOptionsCollection < HTMLCollection "" "" &[], [collections::OPTIONS];
    DOMTokenList "" "" &[], [collections::TOKENS];
    DOMStringMap "" "" &[], [];
    CSSStyleDeclaration "" "" &[], [styles::DECLARATION];
    StyleSheetList "" "" &[], [collections::SIMPLE];
    CSSStyleSheet "" "" &[], [styles::STYLE_SHEET];
    CSSRuleList "" "" &[], [collections::SIMPLE];
    CSSRule "" "STYLE_RULE:1 IMPORT_RULE:3 MEDIA_RULE:4 FONT_FACE_RULE:5 KEYFRAMES_RULE:7 KEYFRAME_RULE:8 NAMESPACE_RULE:10 SUPPORTS_RULE:12" &[], [rules::RULE];
    CSSGroupingRule < CSSRule "" "" &[], [rules::GROUP];
    CSSStyleRule < CSSGroupingRule "" "" &[], [rules::STYLE];
    CSSConditionRule < CSSGroupingRule "" "" &[], [rules::CONDITION];
    CSSMediaRule < CSSConditionRule "" "" &[], [rules::MEDIA];
    CSSSupportsRule < CSSConditionRule "" "" &[], [];
    CSSContainerRule < CSSConditionRule "" "" &[], [rules::CONTAINER];
    CSSLayerBlockRule < CSSGroupingRule "" "" &[], [rules::NAME];
    CSSLayerStatementRule < CSSRule "" "" &[], [rules::NAMES];
    CSSImportRule < CSSRule "" "" &[], [rules::IMPORT, rules::MEDIA];
    CSSNamespaceRule < CSSRule "" "" &[], [rules::NAMESPACE];
    CSSFontFaceRule < CSSRule "" "" &[], [rules::DECLARED];
    CSSKeyframesRule < CSSRule "" "" &[], [rules::NAME, rules::FRAMES];
    CSSKeyframeRule < CSSRule "" "" &[], [rules::FRAME, rules::DECLARED];
    MediaList "" "" &[], [rules::MEDIA_LIST];
    DOMRectReadOnly "" "x:0 y:0 width:0 height:0" &[], [places::RECT];
    DOMRect < DOMRectReadOnly "" "" places::RECT_KINDS, [places::OPEN_RECT];
    DOMRectList "" "" &[], [collections::SIMPLE];
    DOMImplementation "" "" &[], [documents::IMPLEMENTATION];
    DOMParser "" "" &[], [documents::PARSER];
    XMLSerializer "" "" &[], [documents::SERIALIZER];
    DOMException "" "INDEX_SIZE_ERR:1 HIERARCHY_REQUEST_ERR:3 WRONG_DOCUMENT_ERR:4 INVALID_CHARACTER_ERR:5 NOT_FOUND_ERR:8 NOT_SUPPORTED_ERR:9 INVALID_STATE_ERR:11 SYNTAX_ERR:12 NAMESPACE_ERR:14 SECURITY_ERR:18 NETWORK_ERR:19 ABORT_ERR:20 QUOTA_EXCEEDED_ERR:22 TIMEOUT_ERR:23 DATA_CLONE_ERR:25" &[], [];
    Range "" "START_TO_START:0 START_TO_END:1 END_TO_END:2 END_TO_START:3" &[], [documents::RANGE];
    Selection "" "" &[], [documents::SELECTION];
    XPathEvaluator "" "" &[], [searches::MAKERS];
    XPathExpression "" "" &[], [searches::EXPRESSION];
    XPathResult "" "ANY_TYPE:0 NUMBER_TYPE:1 STRING_TYPE:2 BOOLEAN_TYPE:3 UNORDERED_NODE_ITERATOR_TYPE:4 ORDERED_NODE_ITERATOR_TYPE:5 UNORDERED_NODE_SNAPSHOT_TYPE:6 ORDERED_NODE_SNAPSHOT_TYPE:7 ANY_UNORDERED_NODE_TYPE:8 FIRST_ORDERED_NODE_TYPE:9" &[], [searches::RESULT];
    NodeIterator "" "" &[], [nodes::ITERATOR];
    TreeWalker "" "" &[], [nodes::WALKER];
    NodeFilter "" "FILTER_ACCEPT:1 FILTER_REJECT:2 FILTER_SKIP:3 SHOW_ALL:4294967295 SHOW_ELEMENT:1 SHOW_ATTRIBUTE:2 SHOW_TEXT:4 SHOW_CDATA_SECTION:8 SHOW_PROCESSING_INSTRUCTION:64 SHOW_COMMENT:128 SHOW_DOCUMENT:256 SHOW_DOCUMENT_TYPE:512 SHOW_DOCUMENT_FRAGMENT:1024" &[], [];
    CustomElementRegistry "" "" &[], [customs::REGISTRY];
    ElementInternals "" "" &[], [customs::INTERNALS];
    CustomStateSet "" "" &[], [customs::STATE_SET];
    Location "" "" &[], [window::LOCATION, window::LOCATION_PARTS];
    History "" "" &[], [window::HISTORY];
    Navigator "" "" &[], [window::NAVIGATOR];
    Screen "" "" &[], [window::SCREEN];
    Performance < EventTarget "" "" &[], [timings::PERFORMANCE];
    MediaQueryList < EventTarget "" "" &[], [window::MEDIA];
    IdleDeadline "" "didTimeout" &[], [timings::DEADLINE];
    Scheduler "" "" &[], [timings::SCHEDULER];
    PerformanceEntry "" "name:text entryType:text startTime:0 duration:0" &[], [timings::ENTRY];
    PerformanceMark < PerformanceEntry "" "detail:null" &[], [];
    PerformanceMeasure < PerformanceEntry "" "detail:null" &[], [];
    PerformanceObserver "" "" timings::KINDS, [timings::OBSERVER];
    PerformanceObserverEntryList "" "" &[], [timings::LIST];
    Storage "" "" &[], [window::STORAGE];
    Crypto "" "" &[], [secrets::CRYPTO];
    SubtleCrypto "" "" &[], [secrets::SUBTLE];
    URL "" "" links::STATICS, [links::PARTS, links::LINK];
    URLSearchParams "" "" &[], [pairs::PAIRS, pairs::ALL, pairs::PARAMETERS];
    Headers "" "" &[], [pairs::PAIRS, pairs::HEADERS];
    FormData "" "" &[], [pairs::PAIRS, pairs::ALL];
    PairIterator "" "" &[], [pairs::WALK];
    Request "" "method:text url:text mode:text credentials:text redirect:text cache:text referrer:text referrerPolicy:text integrity:text keepalive destination:text" &[], [loads::BODY, loads::REQUEST];
    Response "" "status:0 statusText:text ok redirected type:text url:text" loads::RESPONSES, [loads::BODY];
    XMLHttpRequestEventTarget < EventTarget "" "" &[], [];
    XMLHttpRequestUpload < XMLHttpRequestEventTarget "" "" &[], [];
    XMLHttpRequest < XMLHttpRequestEventTarget "" "UNSENT:0 OPENED:1 HEADERS_RECEIVED:2 LOADING:3 DONE:4" &[], [loads::LOADER];
    Blob "" "size:0 type:text" &[], [bytes::BLOB];
    File < Blob "" "name:text lastModified:0 webkitRelativePath:text" &[], [];
    FileReader < EventTarget "" "EMPTY:0 LOADING:1 DONE:2 readyState:0 result:null error:null" &[], [bytes::READER];
    TextEncoder "" "" &[], [bytes::ENCODER];
    TextDecoder "" "encoding:text fatal ignoreBOM" &[], [bytes::DECODER];
    ReadableStream "" "" &[], [streams::STREAM];
    ReadableStreamDefaultReader "" "" &[], [streams::STREAM_READER];
    ReadableStreamDefaultController "" "" &[], [streams::STREAM_CONTROLLER];
    MessageChannel "" "port1:null port2:null" &[], [];
    WindowProxy "" "" &[], [super::relatives::WINDOW];
    LocationProxy "" "" &[], [super::relatives::LOCATION];
    MessagePort < EventTarget "" "" &[], [copies::PORT];
    IntersectionObserver "" "" &[], [watchers::WATCHER, watchers::SIGHTS];
    IntersectionObserverEntry "" "boundingClientRect:null intersectionRect:null rootBounds:null intersectionRatio:0 isIntersecting target:null time:0" &[], [];
    ResizeObserver "" "" &[], [watchers::WATCHER];
    ResizeObserverEntry "" "target:null contentRect:null borderBoxSize:null contentBoxSize:null devicePixelContentBoxSize:null" &[], [];
    ResizeObserverSize "" "inlineSize:0 blockSize:0" &[], [];
    AbortController "" "" &[], [events::CONTROLLER];
    AbortSignal < EventTarget "" "" events::SIGNALS, [events::SIGNAL];
    MutationObserver "" "" &[], [observers::OBSERVER];
    MutationRecord "" "type:text target:null addedNodes:list removedNodes:list previousSibling:null nextSibling:null attributeName:null attributeNamespace:null oldValue:null" &[], [];
    Event "" "NONE:0 CAPTURING_PHASE:1 AT_TARGET:2 BUBBLING_PHASE:3" &[], [events::EVENT];
    CustomEvent < Event "" "detail:null" &[], [events::CUSTOM];
    UIEvent < Event "" "view:null detail:0" &[], [];
    MouseEvent < UIEvent "" "screenX:0 screenY:0 clientX:0 clientY:0 button:0 buttons:0 relatedTarget:null ctrlKey shiftKey altKey metaKey movementX:0 movementY:0" &[], [events::MOUSE, events::KEYS];
    PointerEvent < MouseEvent "" "pointerId:0 width:1 height:1 pressure:0 tangentialPressure:0 tiltX:0 tiltY:0 twist:0 pointerType:text isPrimary persistentDeviceId:0" &[], [events::POINTER];
    WheelEvent < MouseEvent "" "deltaX:0 deltaY:0 deltaZ:0 deltaMode:0" &[], [];
    DragEvent < MouseEvent "" "dataTransfer:null" &[], [];
    KeyboardEvent < UIEvent "" "key:text code:text location:0 ctrlKey shiftKey altKey metaKey repeat isComposing keyCode:0 charCode:0" &[], [events::KEYS];
    FocusEvent < UIEvent "" "relatedTarget:null" &[], [];
    InputEvent < UIEvent "" "data:null isComposing inputType:text" &[], [];
    CompositionEvent < UIEvent "" "data:text" &[], [];
    TouchEvent < UIEvent "" "touches:list targetTouches:list changedTouches:list ctrlKey shiftKey altKey metaKey" &[], [];
    Touch "" "identifier:0 target:null screenX:0 screenY:0 clientX:0 clientY:0 pageX:0 pageY:0 radiusX:0 radiusY:0 rotationAngle:0 force:0" &[], [];
    TouchList "" "" &[], [collections::SIMPLE];
    ErrorEvent < Event "" "message:text filename:text lineno:0 colno:0 error:undefined" &[], [];
    PromiseRejectionEvent < Event "" "promise:undefined reason:undefined" &[], [];
    HashChangeEvent < Event "" "oldURL:text newURL:text" &[], [];
    PopStateEvent < Event "" "state:null hasUAVisualTransition" &[], [];
    PageTransitionEvent < Event "" "persisted" &[], [];
    ProgressEvent < Event "" "lengthComputable loaded:0 total:0" &[], [];
    MessageEvent < Event "" "data:null origin:text lastEventId:text source:null ports:list" &[], [];
    StorageEvent < Event "" "key:null oldValue:null newValue:null url:text storageArea:null" &[], [];
    SubmitEvent < Event "" "submitter:null" &[], [];
    FormDataEvent < Event "" "formData:null" &[], [];
    ToggleEvent < Event "" "oldState:text newState:text" &[], [];
    AnimationEvent < Event "" "animationName:text elapsedTime:0 pseudoElement:text" &[], [];
    TransitionEvent < Event "" "propertyName:text elapsedTime:0 pseudoElement:text" &[], [];
    ClipboardEvent < Event "" "clipboardData:null" &[], [];
    MediaQueryListEvent < Event "" "media:text matches" &[], [];
    BeforeUnloadEvent < Event "" "returnValue:text" &[], [];
}

impl Sort {
    pub fn class(self) -> &'static Class {
        &CLASSES[self as usize]
    }

    pub fn is_a(self, wanted: Self) -> bool {
        core::iter::successors(Some(self), |sort| sort.class().parent).any(|sort| sort == wanted)
    }

    pub fn named(name: &str) -> Option<Self> {
        let place = CLASSES.iter().position(|class| class.native.name == name)?;
        ALL.get(place).copied()
    }

    fn of_tag(name: &str) -> Option<Self> {
        let mut classes = CLASSES.iter();
        let place = classes.position(|class| {
            !class.tags.is_empty() && class.tags.split(' ').any(|tag| tag == name)
        })?;
        ALL.get(place).copied()
    }
}

const PLAIN_TAGS: &[&str] = &[
    "abbr",
    "acronym",
    "address",
    "article",
    "aside",
    "b",
    "basefont",
    "bdi",
    "bdo",
    "big",
    "center",
    "cite",
    "code",
    "dd",
    "dfn",
    "dt",
    "em",
    "figcaption",
    "figure",
    "footer",
    "header",
    "hgroup",
    "i",
    "kbd",
    "main",
    "mark",
    "nav",
    "nobr",
    "noembed",
    "noframes",
    "noscript",
    "plaintext",
    "rb",
    "rp",
    "rt",
    "rtc",
    "ruby",
    "s",
    "samp",
    "search",
    "section",
    "small",
    "strike",
    "strong",
    "sub",
    "summary",
    "sup",
    "tt",
    "u",
    "var",
    "wbr",
];

pub fn is_known_tag(name: &str) -> bool {
    Sort::of_tag(name).is_some() || PLAIN_TAGS.contains(&name)
}

pub fn sort_of_tag(name: &str) -> Sort {
    Sort::of_tag(name).unwrap_or(Sort::HTMLElement)
}

pub fn sort_of_node(document: &Document, id: NodeId) -> Sort {
    match &document.node(id).content {
        Content::Document if id == Document::ROOT => Sort::HTMLDocument,
        Content::Document => Sort::XMLDocument,
        Content::Fragment if document.host_of(id).is_some() => Sort::ShadowRoot,
        Content::Fragment => Sort::DocumentFragment,
        Content::Doctype { .. } => Sort::DocumentType,
        Content::Text(_) => Sort::Text,
        Content::Comment(_) => Sort::Comment,
        Content::Instruction { .. } => Sort::ProcessingInstruction,
        Content::Element(element) => match element.space {
            Space::Svg => Sort::SVGElement,
            Space::MathMl => Sort::MathMLElement,
            Space::Html => Sort::of_tag(&element.name).unwrap_or_else(|| {
                let is_known = PLAIN_TAGS.contains(&&*element.name);
                if is_known || element.name.contains('-') {
                    Sort::HTMLElement
                } else {
                    Sort::HTMLUnknownElement
                }
            }),
        },
    }
}

pub fn prepare(engine: &mut Engine) -> Vec<ObjectRef> {
    let mut prototypes: Vec<ObjectRef> = Vec::new();
    let mut made: Vec<ObjectRef> = Vec::new();
    for (sort, class) in ALL.iter().zip(CLASSES) {
        let above = class.parent.map(|parent| prototypes[parent as usize]);
        let above = above.unwrap_or_else(|| {
            engine.known(match sort {
                Sort::DOMException => Known::Error,
                Sort::PairIterator => Known::Iterator,
                _ => Known::Object,
            })
        });
        let prototype = engine.heap.plain(Some(above), Kind::Plain);
        let own = engine.add_class(&class.native, prototype, class.statics, &[]);
        for methods in class.methods {
            engine.add_methods(prototype, methods);
        }
        engine.add_tag(prototype, class.native.name);
        if let Some(parent) = class.parent {
            engine.set_prototype(own, Some(made[parent as usize])).ok();
        }
        if *sort != Sort::PairIterator {
            engine.add_global(class.native.name, Value::Object(own));
        }
        if sort.is_a(Sort::Element) {
            reflected::add(engine, prototype, class.details);
        } else {
            fields::add(engine, own, prototype, *sort);
        }
        prototypes.push(prototype);
        made.push(own);
    }
    prototypes
}

fn make(engine: &mut Engine, call: &Call) -> Done<Value> {
    let name = match &engine.heap.object(call.function).kind {
        Kind::Native(native, _) => native.name,
        _ => "",
    };
    let (Some(sort), Some(new_target)) = (Sort::named(name), call.new_target) else {
        let text = alloc::format!("Constructor {name} requires 'new'");
        return Err(engine.wrong(&text));
    };
    let made = if sort.is_a(Sort::Event) {
        events::construct(engine, call, sort)?
    } else if sort.is_a(Sort::HTMLElement) {
        customs::construct(engine, call, sort)?
    } else {
        match sort {
            Sort::EventTarget => Value::Object(engine.new_object()),
            Sort::Text | Sort::Comment | Sort::DocumentFragment | Sort::Document => {
                documents::construct(engine, call, sort)?
            }
            Sort::DOMException => documents::new_exception(engine, call)?,
            Sort::DOMRect | Sort::DOMRectReadOnly => places::new_rect(engine, call, sort)?,
            Sort::DOMParser | Sort::XMLSerializer | Sort::TextEncoder | Sort::XPathEvaluator => {
                Value::Object(super::held(engine, sort, Vec::new()))
            }
            Sort::Range => documents::new_range(engine),
            Sort::AbortController => events::new_controller(engine),
            Sort::MutationObserver => observers::construct(engine, call)?,
            Sort::PerformanceObserver => timings::construct(engine, call)?,
            Sort::PerformanceMark => timings::new_mark(engine, call)?,
            Sort::CSSStyleSheet => styles::new_sheet(engine),
            Sort::URL => links::construct(engine, call)?,
            Sort::URLSearchParams => {
                let init = engine.argument(call, 0);
                Value::Object(pairs::new_parameters(engine, init)?)
            }
            Sort::Headers => {
                let init = engine.argument(call, 0);
                Value::Object(pairs::new_headers(engine, init)?)
            }
            Sort::FormData => Value::Object(pairs::new_form_data(engine, call)?),
            Sort::Request => Value::Object(loads::new_request(engine, call)?),
            Sort::Response => {
                let (body, options) = (engine.argument(call, 0), engine.argument(call, 1));
                loads::new_response(engine, body, options)?
            }
            Sort::XMLHttpRequest => loads::new_loader(engine),
            Sort::Blob | Sort::File => bytes::construct(engine, call, sort)?,
            Sort::FileReader => bytes::new_reader(engine),
            Sort::Path2D => boards::new_track(engine, call)?,
            Sort::ImageData => boards::construct_data(engine, call)?,
            Sort::OffscreenCanvas => boards::construct_loose(engine, call)?,
            Sort::DOMMatrix | Sort::DOMMatrixReadOnly => {
                boards::construct_matrix(engine, call, sort)?
            }
            Sort::DOMPoint | Sort::DOMPointReadOnly => boards::new_point(engine, call, sort)?,
            Sort::TextDecoder => bytes::new_decoder(engine, call)?,
            Sort::ReadableStream => streams::construct(engine, call)?,
            Sort::MessageChannel => copies::new_channel(engine),
            Sort::IntersectionObserver | Sort::ResizeObserver => {
                watchers::construct(engine, call, sort)?
            }
            _ => return Err(engine.wrong("Illegal constructor")),
        }
    };
    if new_target != call.function
        && let Value::Object(object) = made
    {
        let prototype = engine.get(
            Value::Object(new_target),
            choscormobile_script::names::PROTOTYPE,
        )?;
        if let Value::Object(prototype) = prototype {
            engine.set_prototype(object, Some(prototype))?;
        }
    } else if sort == Sort::EventTarget
        && let Value::Object(object) = made
    {
        let prototype = world(engine).prototype(sort);
        engine.set_prototype(object, Some(prototype))?;
    }
    Ok(made)
}
