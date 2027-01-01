--!strict

local controls = require("@choscormobile/controls")
local reactive = require("@choscormobile/reactive")
local view = require("@choscormobile/view")

export type State<T> = reactive.State<T>
export type Computed<T> = reactive.Computed<T>
export type List<T> = reactive.List<T>
export type Key<T> = view.Key<T>

export type Color = "text" | "secondary" | "tertiary" | "accent" | "danger" | "warning" | "success"
	| "surface" | "background" | "separator" | "placeholder" | "white" | "black" | "clear"
	| { read hex: string } | { read light: string, read dark: string }
	| { read color: string | { read hex: string }, read opacity: number }
export type Font = "largeTitle" | "title" | "heading" | "body" | "callout" | "footnote" | "caption" | number
export type Align = "center" | "top" | "bottom" | "leading" | "trailing" | "topLeading" | "topTrailing"
	| "bottomLeading" | "bottomTrailing"
export type Insets = { top: number?, trailing: number?, bottom: number?, leading: number? }
export type Point = { x: number, y: number }
export type Size = { width: number, height: number }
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
export type Action = { label: string, role: Role?, run: (() -> ())? }
export type Drag = { start: Point, at: Point, moved: Point, size: Size, speed: Point }
export type Pinch = { scale: number, rotation: number, center: Point }
export type SwipeAction = { label: string, icon: string?, role: Role?, run: () -> () }
export type Tab<T> = { value: T, label: string, icon: string, badge: (string | number)?, view: () -> View }
export type ToolbarItem = { place: ("leading" | "trailing")?, view: View }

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
export type Transition = "none" | "fade" | "leading" | "trailing" | "top" | "bottom" | "scale"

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
	background: (self: View, Color | Gradient | View, Align?) -> View,
	shadow: (self: View, radius: number, { color: Color?, x: number?, y: number? }?) -> View,
	clip: (self: View, boolean?) -> View,
	rotation: (self: View, degrees: number) -> View,
	theme: (self: View, "light" | "dark") -> View,
	tint: (self: View, Color) -> View,
	fill: (self: View, Color | Gradient) -> View,
	stroke: (self: View, Color | Gradient, width: number?) -> View,
	trim: (self: View, from: number, to: number) -> View,
	color: (self: View, Color) -> View,
	border: (self: View, Color, number?) -> View,
	corner: (self: View, number) -> View,
	opacity: (self: View, number) -> View,
	font: (self: View, Font) -> View,
	bold: (self: View, boolean?) -> View,
	lineLimit: (self: View, number) -> View,
	textAlign: (self: View, "leading" | "center" | "trailing") -> View,
	keyboard: (self: View, "default" | "number") -> View,
	onSubmit: (self: View, () -> ()) -> View,
	disabled: (self: View, boolean?) -> View,
	style: (self: View, Style) -> View,
	apply: (self: View, (View) -> View) -> View,
	id: (self: View, string | number) -> View,
	provide: <T>(self: View, Key<T>, T) -> View,
	offset: (self: View, x: number, y: number) -> View,
	scale: (self: View, number) -> View,
	animate: <T>(self: View, Curve?, T) -> View,
	transition: (self: View, Transition, Curve?) -> View,
	swipeActions: (self: View, { leading: { SwipeAction }?, trailing: { SwipeAction }?, full: boolean? }) -> View,
	refreshable: (self: View, () -> ()) -> View,
	task: <T>(self: View, () -> (), id: T?) -> View,
	searchable: (self: View, State<string>, prompt: string?) -> View,
	overlay: (self: View, View, Align?) -> View,
	aspectRatio: (self: View, ratio: number, ("fit" | "fill")?) -> View,
	fixedSize: (self: View, ("horizontal" | "vertical")?) -> View,
	layoutPriority: (self: View, number) -> View,
	zIndex: (self: View, number) -> View,
	hidden: (self: View, boolean?) -> View,
	touchable: (self: View, boolean) -> View,
	onResize: (self: View, (Rect) -> ()) -> View,
	onScroll: (self: View, ({ offset: number, furthest: number }) -> ()) -> View,
	scroller: (self: View, Scroller) -> View,
	onTap: (self: View, () -> (), count: number?) -> View,
	onLongPress: (self: View, () -> ()) -> View,
	onPinch: (self: View, (Pinch, ended: boolean) -> ()) -> View,
	onPress: (self: View, (pressed: boolean) -> ()) -> View,
	onDrag: (self: View, (Drag, ended: boolean) -> (), ("horizontal" | "vertical")?) -> View,
	onAppear: (self: View, () -> ()) -> View,
	onDisappear: (self: View, () -> ()) -> View,
	onChange: <T>(self: View, T, (T) -> ()) -> View,
	toolbar: (self: View, { ToolbarItem }) -> View,
	sheet: (self: View, State<boolean>, () -> View) -> View,
	cover: (self: View, State<boolean>, () -> View) -> View,
	alert: (self: View, State<boolean>, { title: string, message: string?, actions: { Action }? }) -> View,
}

export type ButtonParts = { label: View, pressed: boolean, disabled: boolean, role: Role }
export type ToggleParts = { label: View, on: boolean, disabled: boolean }
export type SliderParts = { value: number, fraction: number, dragging: boolean, disabled: boolean }
export type StepperParts = { label: View, value: number, less: View, more: View }
export type TextFieldParts = { field: View, focused: boolean, empty: boolean, disabled: boolean }
export type ProgressParts = { fraction: number? }
export type LabelParts = { title: View, icon: View }
export type Choice = { label: string, chosen: boolean, choose: () -> () }
export type PickerParts = { label: View, current: string, choices: { Choice }, open: State<boolean> }
export type ListParts = { content: View, first: boolean, last: boolean }
export type SectionParts = { title: View?, footer: View?, children: { Child } }
export type ScreenParts = { title: View, back: (() -> ())?, leading: { View }, trailing: { View }, search: View?, content: View }
export type SearchParts = { field: View, empty: boolean, clear: () -> () }
export type SwipeActionParts = { label: View, icon: View | false, role: Role }
export type TabParts = { label: View, icon: View, badge: (string | number | false), chosen: boolean, choose: () -> () }
export type TabsParts = { tabs: { TabParts }, content: View }
export type SheetParts = { content: View, close: () -> () }
export type AlertParts = { title: View, message: View?, actions: { View } }

export type Limits = { min: number?, max: number?, step: number? }

type Ui = {
	state: <T>(T) -> State<T>,
	list: <T>({ T }) -> List<T>,
	computed: <T>(() -> T) -> Computed<T>,
	part: <T>(get: () -> T, set: (T) -> ()) -> State<T>,
	untracked: <T>(() -> T) -> T,
	component: <P>((P) -> Body) -> (P) -> View,
	key: <T>(name: string, default: T) -> Key<T>,
	use: <T>(Key<T>) -> T,
	dismiss: () -> (),
	env: Env,
	effect: (() -> ()) -> (),
	scroller: () -> Scroller,
	animate: (Curve, () -> (), done: (() -> ())?) -> (),
	wait: (seconds: number) -> (),
	task: (() -> ()) -> { cancel: () -> () },

	Column: ({ Child }) -> View,
	Row: ({ Child }) -> View,
	Stack: ({ Child }) -> View,
	Group: ({ Child }) -> View,
	Spacer: () -> View,
	Empty: () -> View,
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
	Tabs: <T>(State<T>, { Tab<T> }) -> View,
	List: <T>({ read T }, key: (T) -> string | number, row: (T) -> View) -> View,
	Section: ({ title: string?, footer: string? }, { Child }) -> View,
	Form: ({ Child }) -> View,
	Screen: (title: string, { Child }) -> View,
	Navigation: <R>(List<R>, root: () -> View, screen: (R) -> View) -> View,

	Text: (string) -> View,
	Icon: (string) -> View,
	Label: (title: string, icon: string) -> View,
	Progress: (number?) -> View,

	Button: (string | View, () -> (), { role: Role? }?) -> View,
	Toggle: (string | View, State<boolean>) -> View,
	Slider: (State<number>, Limits?) -> View,
	Stepper: (string | View, State<number>, Limits?) -> View,
	Picker: <T>(string | View, State<T>, { { label: string, value: T } }) -> View,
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
	SheetStyle: ((SheetParts) -> View) -> Style,
	AlertStyle: ((AlertParts) -> View) -> Style,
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
	effect = function(action: () -> ())
		view.effect(action)
	end,
}

for name, control in controls :: any do
	ui[name] = control
end

return (table.freeze(ui) :: any) :: Ui
