--!strict

local controls = require("@choscormobile/controls")
local charts = require("@choscormobile/charts")
local drops = require("@choscormobile/drops")
local dates = require("@choscormobile/dates")
local menus = require("@choscormobile/menus")
local more = require("@choscormobile/more")
local panels = require("@choscormobile/panels")
local reactive = require("@choscormobile/reactive")
local rich = require("@choscormobile/rich")
local saved = require("@choscormobile/saved")
local steps = require("@choscormobile/steps")
local system = require("@choscormobile/system") :: any
local view = require("@choscormobile/view")
local web = require("@choscormobile/web")
local widgets = require("@choscormobile/widgets")

export type State<T> = reactive.State<T>
export type Computed<T> = reactive.Computed<T>
export type List<T> = reactive.List<T>
export type Key<T> = view.Key<T>
export type Date = dates.Date

export type Color = "text" | "secondary" | "tertiary" | "accent" | "danger" | "warning" | "success"
	| "surface" | "background" | "separator" | "placeholder" | "white" | "black" | "clear"
	| { read hex: string } | { read light: string, read dark: string }
	| { read color: string | { read hex: string }, read opacity: number }
export type Material = { material: "thin" | "regular" | "thick" }
export type Blending = "normal" | "multiply" | "screen" | "overlay" | "darken" | "lighten" | "colorDodge" | "colorBurn"
	| "softLight" | "hardLight" | "difference" | "exclusion" | "hue" | "saturation" | "color" | "luminosity"
	| "atop" | "behind" | "erase" | "darker" | "lighter"
export type Font = "largeTitle" | "title" | "heading" | "body" | "callout" | "footnote" | "caption" | number
export type Align = "center" | "top" | "bottom" | "leading" | "trailing" | "topLeading" | "topTrailing"
	| "bottomLeading" | "bottomTrailing"
export type Insets = { top: number?, trailing: number?, bottom: number?, leading: number? }
export type Point = { x: number, y: number }
export type Size = { width: number, height: number }
export type Words = {
	label: string?,
	value: (string | number)?,
	hint: string?,
	language: string?,
	group: string?,
	role: ("plain" | "button" | "toggle" | "slider" | "heading" | "picture" | "field" | "link" | "tab")?,
	chosen: boolean?,
	hidden: boolean?,
}
export type Rect = { x: number, y: number, width: number, height: number }
export type Scroller = {
	scrollTo: (self: Scroller, id: string | number, ("top" | "center" | "bottom" | "leading" | "trailing")?) -> (),
	scrollToOffset: (self: Scroller, number) -> (),
}
export type Env = {
	read theme: "light" | "dark",
	read width: number,
	read height: number,
	read scale: number,
	read textSize: number,
	read phase: "active" | "background",
	read safeTop: number,
	read safeBottom: number,
	read safeLeading: number,
	read safeTrailing: number,
	read calendar: string,
	read locale: "en" | "vi",
	read widthClass: "compact" | "regular",
	read heightClass: "compact" | "regular",
	read orientation: "portrait" | "landscape",
	read reduceMotion: boolean,
	read reduceTransparency: boolean,
	read boldText: boolean,
	read moreContrast: boolean,
	read differentiateWithoutColor: boolean,
	read showBorders: boolean,
	read reduceFlashing: boolean,
	read invertColors: boolean,
	read stillPictures: boolean,
	read screenReader: boolean,
	read switchControl: boolean,
	read lowPower: boolean,
	read dimmed: boolean,
	read screenCaptured: boolean,
	read telex: boolean,
}
export type Frame = {
	width: number?,
	height: number?,
	minWidth: number?,
	maxWidth: number?,
	minHeight: number?,
	maxHeight: number?,
	align: Align?,
}
export type Role = "normal" | "danger" | "cancel"
export type Action = { label: string, icon: string?, role: Role?, disabled: boolean?, keepOpen: boolean?, run: (() -> ())? }
export type Drag = { start: Point, at: Point, moved: Point, size: Size, speed: Point, cancelled: boolean }
export type Pinch = { scale: number, rotation: number, center: Point }
export type SwipeAction = { label: string, icon: string?, role: Role?, run: () -> () }
export type Tab<T> = { value: T, label: string, icon: string, badge: (string | number)?, role: ("normal" | "search")?, hidden: boolean?, view: () -> View }
export type ToolbarItem = { place: ("leading" | "trailing")?, view: View }

export type Stroke = { width: number?, cap: ("round" | "butt" | "square")?, join: ("round" | "miter" | "bevel")?, dash: { number }?, phase: number? }
export type Keyframe = { at: number, value: number, curve: (Curve | "jump")? }
export type CurveName = "default" | "linear" | "ease" | "easeIn" | "easeOut" | "easeInOut" | "spring" | "smooth" | "snappy" | "bouncy"
export type Curve = CurveName | { curve: CurveName?, duration: number?, bounce: number?, delay: number?, repeats: number?, reverses: boolean? }
export type Place = Align | Point
export type Gradient = { read spread: number, read places: { number }, read stops: { { at: number, color: Color } } }
export type Pen = {
	move: (self: Pen, x: number, y: number) -> Pen,
	line: (self: Pen, x: number, y: number) -> Pen,
	quad: (self: Pen, controlX: number, controlY: number, x: number, y: number) -> Pen,
	curve: (self: Pen, x1: number, y1: number, x2: number, y2: number, x: number, y: number) -> Pen,
	arc: (self: Pen, x: number, y: number, radius: number, from: number, to: number) -> Pen,
	close: (self: Pen) -> Pen,
}
export type ScrollPhase = "idle" | "dragging" | "coasting" | "moving"
export type Edge = "leading" | "trailing" | "top" | "bottom"
export type Pose = "none" | "fade" | "scale" | "blur" | Edge
	| { edge: Edge?, x: number?, y: number?, scale: number?, opacity: number?, blur: number? }
	| { Pose }
export type Transition = Pose | "slide" | "push" | { enter: Pose?, leave: Pose? }

export type Weight = "thin" | "light" | "regular" | "medium" | "semibold" | "bold" | "heavy" | "black"
export type ControlSize = "small" | "usual" | "large"
export type Brush = {
	fill: (self: Brush, (Pen) -> (), Color | Gradient) -> View,
	stroke: (self: Brush, (Pen) -> (), Color | Gradient, (number | Stroke)?) -> View,
	place: (self: Brush, View, x: number, y: number) -> View,
}
export type Undo = {
	read add: (name: string, () -> ()) -> (),
	read undo: () -> (),
	read redo: () -> (),
	read next: () -> string?,
	read nextRedo: () -> string?,
	read clear: () -> (),
}
export type Phone = {
	read clipboard: () -> string?,
	read pickFile: (kinds: { string }?) -> { name: string, data: string }?,
	read saveFile: (name: string, data: string) -> boolean,
	read pickPhotos: (most: number?) -> { string },
	read pickContact: () -> { name: string, phone: string?, email: string? }?,
	read setAlarm: (seconds: number?) -> (),
	read isPicking: () -> boolean,
	read offeredFile: () -> string?,
	read finishSaving: (keep: boolean) -> (),
	read finishPicking: (picked: { name: string, phone: string }? | { name: string, file: string }) -> (),
	read getPicture: (address: string) -> string?,
	read forgetPicture: (name: string) -> (),
}
export type Files = {
	read save: (name: string, data: string) -> boolean,
	read read: (name: string) -> string?,
	read picture: (name: string, side: number?) -> string?,
	read delete: (name: string) -> boolean,
	read list: () -> { { name: string, bytes: number } },
}
export type TextState = "waiting" | "sent" | "delivered" | "failed" | "unsure"
export type ArrivedText = {
	read key: number,
	read from: string,
	read at: Date,
	read text: string,
	read isWhole: boolean,
}
export type Texts = {
	read send: (number: string, text: string) -> number?,
	read state: (sent: number) -> TextState?,
	read next: () -> ArrivedText?,
	read keep: (key: number) -> boolean,
	read change: () -> boolean,
}
export type FetchOptions = {
	read method: ("GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE")?,
	read headers: { [string]: string }?,
	read body: string?,
	read browse: boolean?,
}
export type FetchAnswer = { read status: number, read headers: { [string]: string }, read cookies: { string }, read body: string }
export type FetchFailure =
	"notAllowed"
	| "noNetwork"
	| "noSuchName"
	| "noAnswer"
	| "notTrusted"
	| "notEncrypted"
	| "badRequest"
	| "damaged"
export type Settings = {
	read language: "en" | "vi",
	read colors: "light" | "dark" | "automatic",
	read textSize: number,
	read boldText: boolean,
	read moreContrast: boolean,
	read reduceMotion: boolean,
	read reduceTransparency: boolean,
	read screenOffAfter: number,
}
export type SettingsChange = {
	read language: ("en" | "vi")?,
	read colors: ("light" | "dark" | "automatic")?,
	read textSize: number?,
	read boldText: boolean?,
	read moreContrast: boolean?,
	read reduceMotion: boolean?,
	read reduceTransparency: boolean?,
	read screenOffAfter: number?,
}
export type StoredApp = {
	read id: number,
	read size: number,
	read icon: string,
	read color: string,
	read name: string,
	read vietnamese: string,
	read canRemove: boolean,
	read internet: boolean?,
}
export type Addresses = { read v4: string?, read v6: string? }
export type StoredSystem = { read version: number, read updates: string? }
export type Storage = {
	read system: StoredSystem?,
	read free: number,
	read total: number,
	read version: string,
	read addresses: Addresses,
	read apps: { StoredApp },
}
export type SystemSettings = {
	read storage: () -> Storage?,
	read removeApp: (id: number) -> boolean,
	read allowInternet: (id: number, isAllowed: boolean) -> boolean,
	read updateSystem: (step: string, piece: string?) -> string?,
	read textSizes: { number },
	read screenTimes: { number },
	read read: () -> Settings?,
	read change: (changes: SettingsChange) -> boolean,
	read changePasscode: () -> boolean,
}
export type PictureOptions = { fit: ("natural" | "inside" | "cover" | "stretch")?, density: number? }
export type RemoteOptions = PictureOptions & { placeholder: View?, failed: View? }
export type Child = View | false
export type Body = () -> View
export type Style = { read key: any, read draw: any }

export type View = {
	read kind: string,
	padding: (self: View, number | Insets) -> View,
	gap: (self: View, number) -> View,
	width: (self: View, number) -> View,
	height: (self: View, number) -> View,
	frame: (self: View, Frame) -> View,
	grow: (self: View, number?) -> View,
	align: (self: View, Align) -> View,
	background: (self: View, Color | Gradient | Material | View, Align?) -> View,
	shadow: (self: View, radius: number, { color: Color?, x: number?, y: number? }?) -> View,
	clip: (self: View, boolean?) -> View,
	rotation: (self: View, degrees: number) -> View,
	rotate3d: (self: View, degrees: number, axis: "x" | "y" | "z" | { x: number?, y: number?, z: number? }, {
		anchor: (Align | Point)?,
		depth: number?,
		perspective: number?,
	}?) -> View,
	transform: (self: View, { { number } }) -> View,
	theme: (self: View, "light" | "dark") -> View,
	direction: (self: View, "leftToRight" | "rightToLeft") -> View,
	flipsWithDirection: (self: View, boolean?) -> View,
	tint: (self: View, Color) -> View,
	fill: (self: View, Color | Gradient) -> View,
	stroke: (self: View, Color | Gradient, (number | Stroke)?) -> View,
	trim: (self: View, from: number, to: number) -> View,
	color: (self: View, Color) -> View,
	border: (self: View, Color, number?) -> View,
	corner: (self: View, "concentric" | number | { topLeading: number?, topTrailing: number?, bottomLeading: number?, bottomTrailing: number? }, least: number?) -> View,
	opacity: (self: View, number) -> View,
	blur: (self: View, number) -> View,
	brightness: (self: View, number) -> View,
	contrast: (self: View, number) -> View,
	saturation: (self: View, number) -> View,
	hueRotate: (self: View, number) -> View,
	invert: (self: View, boolean?) -> View,
	multiply: (self: View, Color) -> View,
	blend: (self: View, Blending) -> View,
	flatten: (self: View) -> View,
	mask: (self: View, View, Align?) -> View,
	font: (self: View, Font) -> View,
	bold: (self: View, boolean?) -> View,
	lineLimit: (self: View, number) -> View,
	lineSpacing: (self: View, number) -> View,
	letterSpacing: (self: View, number) -> View,
	underline: (self: View, boolean?) -> View,
	italic: (self: View, boolean?) -> View,
	strikethrough: (self: View, boolean?) -> View,
	evenDigits: (self: View, boolean?) -> View,
	shrinkText: (self: View, least: number) -> View,
	truncate: (self: View, "start" | "middle" | "end") -> View,
	textCase: (self: View, "normal" | "upper" | "lower") -> View,
	textAlign: (self: View, "leading" | "center" | "trailing") -> View,
	keyboard: (self: View, "default" | "number" | "digits" | "phone" | "email" | "address") -> View,
	submitLabel: (self: View, "return" | "done" | "go" | "next" | "search" | "send") -> View,
	autocorrect: (self: View, boolean) -> View,
	contentType: (self: View, "name" | "email" | "phone" | "webAddress" | "streetAddress" | "username" | "password" | "code") -> View,
	capitals: (self: View, "never" | "words" | "sentences" | "always") -> View,
	snaps: (self: View, "free" | "pages" | "views") -> View,
	pinned: (self: View, boolean?) -> View,
	onSubmit: (self: View, () -> ()) -> View,
	disabled: (self: View, boolean?) -> View,
	iconStyle: (self: View, { size: ("small" | "medium" | "large")?, variant: ("none" | "circle" | "square" | "slash")? }) -> View,
	borderShape: (self: View, "capsule" | "rectangle" | number) -> View,
	gridAlign: (self: View, Align) -> View,
	baseline: (self: View, number) -> View,
	onVisibleItems: (self: View, ({ string | number }) -> ()) -> View,
	style: (self: View, Style) -> View,
	apply: (self: View, (View) -> View) -> View,
	id: (self: View, string | number) -> View,
	provide: <T>(self: View, Key<T>, T) -> View,
	offset: (self: View, x: number, y: number) -> View,
	position: (self: View, x: number, y: number) -> View,
	weight: (self: View, Weight) -> View,
	labels: (self: View, boolean?) -> View,
	controlSize: (self: View, ControlSize) -> View,
	editing: (self: View, State<boolean>) -> View,
	onOpenLink: (self: View, (address: string) -> boolean?) -> View,
	pageTransition: (self: View, Transition) -> View,
	scale: (self: View, number) -> View,
	animate: <T>(self: View, Curve?, T) -> View,
	transition: (self: View, Transition, Curve?) -> View,
	contentTransition: (self: View, "none" | "fade" | "number" | "countdown" | "symbol" | { enter: Pose?, leave: Pose? }) -> View,
	scrollTransition: (self: View, Pose | { before: Pose?, after: Pose? }) -> View,
	shared: (self: View, name: string | number) -> View,
	swipeActions: (self: View, { leading: { SwipeAction }?, trailing: { SwipeAction }?, full: boolean? }) -> View,
	refreshable: (self: View, () -> ()) -> View,
	task: <T>(self: View, () -> (), id: T?) -> View,
	searchable: (self: View, State<string>, (string | SearchOptions)?) -> View,
	overlay: (self: View, View, Align?) -> View,
	aspectRatio: (self: View, ratio: number, ("fit" | "fill")?) -> View,
	fixedSize: (self: View, ("horizontal" | "vertical")?) -> View,
	layoutPriority: (self: View, number) -> View,
	zIndex: (self: View, number) -> View,
	hidden: (self: View, boolean?) -> View,
	touchable: (self: View, boolean) -> View,
	onVisible: (self: View, (boolean) -> ()) -> View,
	hitShape: (self: View, "rectangle" | "circle", reach: number?) -> View,
	gridSpan: (self: View, columns: number) -> View,
	onResize: (self: View, (Rect) -> ()) -> View,
	onAdjust: (self: View, (up: boolean) -> ()) -> View,
	describe: (self: View, Words) -> View,
	language: (self: View, code: string) -> View,
	focusable: (self: View, (boolean | State<boolean>)?) -> View,
	screenReaderFocus: (self: View, State<boolean>) -> View,
	onScroll: (self: View, ({ offset: number, furthest: number, phase: ScrollPhase }) -> ()) -> View,
	onScrollPhase: (self: View, (now: ScrollPhase, before: ScrollPhase) -> ()) -> View,
	scroller: (self: View, Scroller) -> View,
	scroll: (self: View, ScrollOptions) -> View,
	bar: (self: View, "top" | "bottom", View) -> View,
	badge: (self: View, (string | number)?) -> View,
	row: (self: View, RowOptions) -> View,
	selection: <T>(self: View, State<T>) -> View,
	redacted: (self: View, boolean?) -> View,
	selectable: (self: View, boolean?) -> View,
	popover: (self: View, State<boolean>, () -> View) -> View,
	onTap: (self: View, (at: Point) -> (), count: number?) -> View,
	ignoreSafeArea: (self: View, ("top" | "bottom" | "leading" | "trailing")?) -> View,
	systemBars: (self: View, ("dark" | "plain")?) -> View,
	safeAreaInset: (self: View, "top" | "bottom", View) -> View,
	contentMargins: (self: View, number | Insets) -> View,
	touches: (self: View, "first" | "along" | "usual") -> View,
	onLongPress: (self: View, () -> ()) -> View,
	onPinch: (self: View, (Pinch, ended: boolean) -> ()) -> View,
	onPress: (self: View, (pressed: boolean) -> ()) -> View,
	onDrag: (self: View, (Drag, ended: boolean) -> (), ("horizontal" | "vertical" | "held")?) -> View,
	report: <T>(self: View, Key<T>, T) -> View,
	onReport: <T>(self: View, Key<T>, ({ T }) -> ()) -> View,
	shortcut: (self: View, keys: string, (string) -> ()) -> View,
	onKey: (self: View, (key: string) -> boolean?) -> View,
	iconEffect: (self: View, "bounce" | "pulse" | "wiggle" | "spin", when: any?) -> View,
	repeats: (self: View, boolean?) -> View,
	effect: (self: View, (View, Rect) -> View) -> View,
	textSize: (self: View, number | { min: number?, max: number? }) -> View,
	findBar: (self: View, Finder) -> View,
	container: (self: View) -> View,
	relativeFrame: (self: View, "horizontal" | "vertical" | "both", (number | (length: number) -> number)?) -> View,
	alignGuide: (self: View, "leading" | "trailing" | "center" | "top" | "bottom", (Size) -> number) -> View,
	draggable: (self: View, any, { preview: (() -> View)?, all: (() -> { any })?, onEnd: ((dropped: boolean) -> ())? }?) -> View,
	dropTarget: (self: View, DropOptions) -> View,
	onMove: (self: View, (from: number, to: number) -> ()) -> View,
	onAppear: (self: View, () -> ()) -> View,
	onDisappear: (self: View, () -> ()) -> View,
	onChange: <T>(self: View, T, (T) -> ()) -> View,
	toolbar: (self: View, { ToolbarItem }) -> View,
	sheet: (self: View, State<boolean>, () -> View, SheetOptions?) -> View,
	cover: (self: View, State<boolean>, () -> View) -> View,
	choices: (self: View, State<boolean>, { title: string?, message: string?, actions: { Action }, cancel: (string | boolean)? }) -> View,
	contextMenu: (self: View, { Action }) -> View,
	focused: <T>(self: View, State<T>, value: T?) -> View,
	alert: (self: View, State<boolean>, { title: string, message: string?, actions: { Action }? }) -> View,
}

export type ButtonParts = { label: View, pressed: boolean, disabled: boolean, role: Role, size: ControlSize, corner: number | false }
export type ToggleParts = { label: View, on: boolean, disabled: boolean }
export type SliderParts = { value: number, fraction: number, dragging: boolean, disabled: boolean }
export type StepperParts = { label: View, value: number, less: View, more: View }
export type TextFieldParts = { field: View, focused: boolean, empty: boolean, disabled: boolean }
export type ProgressParts = { fraction: number? }
export type LabelParts = { title: View, icon: View }
export type Choice = { label: string, chosen: boolean, choose: () -> () }
export type PickerParts = { label: View, current: string, choices: { Choice }, open: State<boolean> }
export type ListParts = {
	content: View,
	first: boolean,
	last: boolean,
	chosen: boolean,
	divided: boolean,
	insets: Insets?,
	background: Color?,
}
export type SectionOptions = {
	title: string?,
	footer: string?,
	open: State<boolean>?,
	prominent: boolean?,
	spacing: number?,
	margins: (number | Insets)?,
	divided: boolean?,
}
export type ChartPoint = { x: string | number | Date, y: number, low: number?, series: string?, size: number? }
export type Mark = {
	draw: "bars" | "line" | "area" | "points" | "rule" | "sectors",
	points: { ChartPoint }?,
	x: (string | number | Date)?,
	y: number?,
	name: string?,
	color: Color?,
	width: number?,
	dash: { number }?,
	bend: ("straight" | "smooth" | "steps")?,
	symbol: ("circle" | "square")?,
	size: number?,
	grouped: boolean?,
	stacked: boolean?,
	hole: number?,
	gap: number?,
}
export type Axis = {
	label: string?,
	min: (number | Date)?,
	max: (number | Date)?,
	step: number?,
	ticks: number?,
	order: { string }?,
	format: ((any) -> string)?,
	hidden: boolean?,
	lines: boolean?,
}
export type ChartOptions = {
	title: string?,
	x: Axis?,
	y: Axis?,
	legend: boolean?,
	colors: { [string | number]: Color }?,
	selection: State<any>?,
	visible: number?,
	scroller: any?,
	center: View?,
	over: ((place: (x: any, y: number) -> Point, Size) -> View)?,
}
export type ChartParts = { plot: View, legend: { { name: string, color: Color, opacity: number } } }
export type Cookie = { read site: string, read onlyHere: boolean, read path: string, read name: string, read value: string, read ends: number?, read sharing: string?, read isHidden: boolean? }
export type Stored = { read origin: string, read data: string }
export type WebPage = {
	read address: State<string>,
	read title: State<string>,
	read isLoading: State<boolean>,
	read failure: State<FetchFailure | "unknownKind" | "stopped" | false>,
	read canGoBack: State<boolean>,
	read canGoForward: State<boolean>,
	read load: (self: WebPage, address: string) -> (),
	read reload: (self: WebPage) -> (),
	read stop: (self: WebPage) -> (),
	read back: (self: WebPage) -> (),
	read forward: (self: WebPage) -> (),
	read goToTop: (self: WebPage) -> (),
}
export type Finder = {
	read shown: State<boolean>,
	read query: State<string>,
	read current: State<number>,
	read count: () -> number,
	read next: (self: Finder) -> (),
	read previous: (self: Finder) -> (),
}
export type FindParts = { field: View, place: string, previous: () -> (), next: () -> (), close: () -> () }
export type DropOptions = {
	onDrop: (items: { any }, at: Point) -> boolean?,
	accepts: ((any) -> boolean)?,
	onMove: ((at: Point?) -> ())?,
	opens: (() -> ())?,
	over: State<boolean>?,
}
export type Column<T> = { title: string, value: (T) -> string | number, draw: ((T) -> View)?, width: number?, align: Align? }
export type Order = { column: number, descending: boolean? }
export type TableParts = { header: View, rows: View }
export type SectionParts = { open: boolean, toggle: (() -> ())?, prominent: boolean, spacing: number, title: View?, footer: View?, children: { Child } }
export type ScreenParts = { title: View, back: (() -> ())?, leading: { View }, trailing: { View }, search: View?, content: View }
export type SearchOptions = {
	prompt: string?,
	active: State<boolean>?,
	scope: State<any>?,
	scopes: { { label: string, value: any } }?,
	suggestions: ((words: string) -> { string })?,
}
export type SearchParts = {
	field: View,
	empty: boolean,
	clear: () -> (),
	scopes: { Choice }?,
	suggestions: { { label: string, choose: () -> () } },
}
export type PopoverParts = { content: View, anchor: Rect, close: () -> () }
export type RowOptions = { divided: boolean?, insets: Insets?, background: Color?, selectable: boolean? }
export type ScrollOptions = {
	start: ("top" | "bottom")?,
	enabled: boolean?,
	keyboard: ("stays" | "closes")?,
	bars: boolean?,
}
export type SwipeActionParts = { label: View, icon: View | false, role: Role }
export type TabParts = { label: View, icon: View, badge: (string | number | false), chosen: boolean, choose: () -> () }
export type TabsParts = { tabs: { TabParts }, content: View, accessory: View | false }
export type SheetOptions = { sizes: { "small" | "medium" | "large" | number }?, locked: boolean? }
export type SheetParts = {
	content: View,
	close: () -> (),
	pulled: number,
	height: number?,
	drag: (Drag, ended: boolean) -> (),
}
export type PagesParts = { content: View, count: number, current: number }
export type AlertParts = { title: View, message: View?, actions: { View } }

export type MenuParts = { items: { View }, anchor: Rect, close: () -> (), nearestFirst: boolean }
export type ChoicesParts = { title: View?, message: View?, items: { View }, close: () -> () }
export type Day = { day: number, chosen: boolean, today: boolean, disabled: boolean, choose: () -> () }
export type DatePickerParts = {
	month: Date,
	weekdays: { string },
	skipped: number,
	days: { Day },
	before: () -> (),
	after: () -> (),
	time: { hour: View, minute: View }?,
}
export type DisclosureParts = { label: View, open: boolean, children: { Child }, toggle: () -> () }
export type ValueParts = { label: View, value: View }
export type BoxParts = { title: View?, children: { Child } }
export type NoticeParts = { icon: View?, title: View, message: View?, actions: { View } }
export type GaugeParts = { label: View, value: View, fraction: number }

export type ColorPickerParts = { label: View, color: Color, open: State<boolean>, dials: { { name: string, slider: View } } }
export type SplitParts = { axis: "horizontal" | "vertical" }

export type Limits = { min: number?, max: number?, step: number? }
export type SliderLimits = { min: number?, max: number?, step: number?, label: string? }

export type WidgetSize = "small" | "medium" | "large"
export type WidgetEntry = { at: (Date | number)?, view: View, link: string? }
export type WidgetOptions = {
	title: string,
	about: string?,
	sizes: { WidgetSize }?,
	views: (WidgetSize) -> View | { WidgetEntry },
}

type Ui = {
	state: <T>(T) -> State<T>,
	list: <T>({ T }) -> List<T>,
	undo: Undo,
	phone: Phone,
	files: Files,
	texts: Texts,
	fetch: (address: string, options: FetchOptions?) -> (FetchAnswer?, FetchFailure?),
	settings: SystemSettings,
	query: <T>(List<T> | State<{ T }>, { where: ((T) -> boolean)?, sort: (string | (T, T) -> boolean)?, most: number? }) -> Computed<{ T }>,
	parts: (View) -> { View },
	computed: <T>(() -> T) -> Computed<T>,
	part: <T>(get: () -> T, set: (T) -> ()) -> State<T>,
	untracked: <T>(() -> T) -> T,
	copy: (text: string) -> (),
	openLink: (address: string) -> (),
	share: (text: string) -> (),
	announce: (text: string) -> (),
	buzz: (("light" | "medium" | "strong" | "success" | "warning" | "failure")?) -> (),
	saved: <T>(name: string, initial: T) -> State<T>,
	widget: (name: string, WidgetOptions) -> (),
	liveCard: (name: string, { title: string, about: string?, views: ("compact" | "expanded") -> View | { view: View, ends: Date | number } | nil }) -> (),
	quickControl: (name: string, { title: string, icon: string, on: (() -> boolean)?, run: () -> () }) -> (),
	onLink: ((link: string) -> ()) -> (),
	render: (View, Size) -> string?,
	now: () -> Date,
	clock: () -> number,
	date: ({ year: number, month: number, day: number, hour: number?, minute: number?, second: number? }) -> Date,
	add: (Date, { years: number?, months: number?, days: number?, hours: number?, minutes: number?, seconds: number? }) -> Date,
	between: (from: Date, to: Date) -> number,
	weekday: (Date) -> number,
	daysIn: (year: number, month: number) -> number,
	formatDate: (Date, pattern: string?) -> string,
	formatNumber: (number, { places: number?, groups: boolean?, before: string?, after: string? }?) -> string,
	component: <P>((P) -> Body) -> (P) -> View,
	key: <T>(name: string, default: T) -> Key<T>,
	use: <T>(Key<T>) -> T,
	dismiss: () -> (),
	env: Env,
	effect: (() -> ()) -> (),
	scroller: () -> Scroller,
	animate: (Curve, () -> (), done: (() -> ())?) -> (),
	withoutAnimation: (() -> ()) -> (),
	wait: (seconds: number) -> (),
	task: (() -> ()) -> { cancel: () -> () },

	Column: ({ Child }) -> View,
	Row: ({ Child }) -> View,
	Stack: ({ Child }) -> View,
	Group: ({ Child }) -> View,
	Spacer: () -> View,
	Empty: () -> View,
	Arrange: ({ View }, (sizes: { Size }, room: Size) -> ({ Point }, Size)) -> View,
	Flow: ({ View }, gap: number?) -> View,
	Letters: (words: string, (letter: View, index: number, count: number) -> View) -> View,
	FitFirst: (({ View }) -> View) & (("horizontal" | "vertical", { View }) -> View),
	Measured: ((Size) -> View) -> View,
	Divider: () -> View,
	Scroll: ("vertical" | "horizontal", { Child }) -> View,
	Each: <T>({ read T }, key: (T) -> string | number, (T) -> View) -> View,
	Grid: (columns: number | { min: number }, { Child }) -> View,
	Picture: (name: string, { fit: ("natural" | "inside" | "cover" | "stretch")?, density: number? }?) -> View,
	Rectangle: () -> View,
	Circle: () -> View,
	Capsule: () -> View,
	Ellipse: () -> View,
	Path: (Size, (Pen) -> ()) -> View,
	linearGradient: ({ read Color | { read at: number, read color: Color } }, from: Place?, to: Place?) -> Gradient,
	radialGradient: ({ read Color | { read at: number, read color: Color } }, radius: number, center: Place?) -> Gradient,
	angularGradient: ({ read Color | { read at: number, read color: Color } }, start: number?, center: Place?) -> Gradient,
	Tabs: <T>(State<T>, { Tab<T> }, accessory: View?) -> View,
	Pages: (State<number>, { View }) -> View,
	List: <T>({ read T }, key: (T) -> string | number, row: (T) -> View) -> View,
	Section: (SectionOptions, { Child }) -> View,
	Form: ({ Child }) -> View,
	Screen: (title: string, { Child }) -> View,
	Navigation: <R>(List<R>, root: () -> View, screen: (R) -> View) -> View,

	Text: (string | number | { string | number | View }) -> View,
	Icon: (string) -> View,
	Label: (title: string, icon: string) -> View,
	Progress: (number?) -> View,

	Button: (string | View, () -> (), { role: Role? }?) -> View,
	Link: (string | View, address: string) -> View,
	Toggle: (string | View, State<boolean>) -> View,
	Slider: (State<number>, SliderLimits?) -> View,
	Stepper: (string | View, State<number>, Limits?) -> View,
	Picker: <T>(string | View, State<T>, { { label: string, value: T } }) -> View,
	Menu: (string | View, { Action }, { indicator: boolean?, nearestFirst: boolean? }?) -> View,
	DatesPicker: (State<{ Date }>) -> View,
	finder: () -> Finder,
	webPage: ({ cookies: State<{ Cookie }>?, stored: State<{ Stored }>? }?) -> WebPage,
	WebView: (WebPage) -> View,
	RichText: (string, { marks: boolean?, links: (false | { "link" | "email" | "phone" })?, show: (() -> ())? }?) -> View,
	Chart: ({ Mark }, ChartOptions?) -> View,
	Table: <T>({ Column<T> }, { read T }, key: (T) -> string | number, { order: State<Order?>?, selection: State<any>? }?) -> View,
	isPresented: () -> boolean,
	around: { read enabled: boolean, read direction: "leftToRight" | "rightToLeft", read editing: boolean, read presented: boolean, read controlSize: string },
	DatePicker: (State<Date>, { time: boolean?, minuteStep: number?, from: Date?, to: Date? }?) -> View,
	Canvas: ((Brush, Size) -> ()) -> View,
	RemotePicture: (address: string, RemoteOptions?) -> View,
	ColorPicker: (string | View, State<any>) -> View,
	DateText: (Date, ("date" | "time" | "relative" | "timer")?) -> View,
	EditButton: (State<boolean>) -> View,
	Split: ("horizontal" | "vertical", { View }, { share: State<number>?, least: number? }?) -> View,
	SplitNavigation: (State<any>, list: () -> View, detail: () -> View, { width: number? }?) -> View,
	Disclosure: (string | View, { Child }, State<boolean>?) -> View,
	Value: (string | View, string | number | View) -> View,
	Box: (string | View | nil, { Child }) -> View,
	Notice: (title: string, { icon: string?, message: string?, actions: { View }? }?) -> View,
	Gauge: (string | View, number, { min: number?, max: number?, shown: string? }?) -> View,
	Timeline: (every: number, (Date) -> View) -> View,
	Phases: <P>({ P }, (P) -> View, { when: any?, curve: ((P) -> Curve?)? }?) -> View,
	Keyframes: ({ [string]: { Keyframe } }, (values: { [string]: number }) -> View, { when: any?, repeats: boolean? }?) -> View,
	valuesAt: ({ [string]: { Keyframe } }, seconds: number) -> { [string]: number },
	TextArea: (placeholder: string, State<string>) -> View,
	TextField: (placeholder: string, State<string>, { secure: boolean?, multiline: boolean? }?) -> View,

	ButtonStyle: ((ButtonParts) -> View) -> Style,
	ToggleStyle: ((ToggleParts) -> View) -> Style,
	SliderStyle: ((SliderParts) -> View) -> Style,
	StepperStyle: ((StepperParts) -> View) -> Style,
	PickerStyle: ((PickerParts) -> View) -> Style,
	TextFieldStyle: ((TextFieldParts) -> View) -> Style,
	ProgressStyle: ((ProgressParts) -> View) -> Style,
	LabelStyle: ((LabelParts) -> View) -> Style,
	ListStyle: ((ListParts) -> View) -> Style,
	SectionStyle: ((SectionParts) -> View) -> Style,
	ScreenStyle: ((ScreenParts) -> View) -> Style,
	SearchStyle: ((SearchParts) -> View) -> Style,
	SwipeActionStyle: ((SwipeActionParts) -> View) -> Style,
	TabsStyle: ((TabsParts) -> View) -> Style,
	PagesStyle: ((PagesParts) -> View) -> Style,
	SheetStyle: ((SheetParts) -> View) -> Style,
	AlertStyle: ((AlertParts) -> View) -> Style,
	PopoverStyle: ((PopoverParts) -> View) -> Style,
	MenuStyle: ((MenuParts) -> View) -> Style,
	ChoicesStyle: ((ChoicesParts) -> View) -> Style,
	DatePickerStyle: ((DatePickerParts) -> View) -> Style,
	DisclosureStyle: ((DisclosureParts) -> View) -> Style,
	ValueStyle: ((ValueParts) -> View) -> Style,
	BoxStyle: ((BoxParts) -> View) -> Style,
	NoticeStyle: ((NoticeParts) -> View) -> Style,
	ColorPickerStyle: ((ColorPickerParts) -> View) -> Style,
	SplitStyle: ((SplitParts) -> View) -> Style,
	FindStyle: ((FindParts) -> View) -> Style,
	ChartStyle: ((ChartParts) -> View) -> Style,
	TableStyle: ((TableParts) -> View) -> Style,
	GaugeStyle: ((GaugeParts) -> View) -> Style,
}

local ui: { [string]: any } = {
	state = reactive.state,
	list = reactive.list,
	computed = reactive.computed,
	part = reactive.part,
	untracked = reactive.untracked,
	component = view.component,
	key = view.key,
	use = view.use,
	copy = system.copy,
	openLink = system.openLink,
	share = system.share,
	announce = system.announce,
	buzz = system.buzz,
	saved = saved.saved,
	widget = widgets.widget,
	liveCard = widgets.liveCard,
	quickControl = widgets.quickControl,
	onLink = widgets.onLink,
	render = function(made: any, size: any): string?
		return view.render(made, size)
	end,
	effect = function(action: () -> ())
		view.effect(action)
	end,
}

for _, group in { charts, controls, dates, drops, menus, more, panels, rich, steps, web } :: { any } do
	for name, control in group do
		ui[name] = control
	end
end

return (table.freeze(ui) :: any) :: Ui
