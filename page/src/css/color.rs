use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use choscormobile_math as math;
use choscormobile_ui::Rgba;

use super::calc;
use super::names;
use super::tokens::{Cursor, Token};
use super::values::{Amount, Kind, Scale, Unit};

const DEEPEST: u8 = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Color {
    Plain(Rgba),
    Current,
    Later(Rc<str>),
}

#[derive(Debug)]
pub struct Palette {
    pub current: Rgba,
    pub is_dark: bool,
    used: Cell<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Space {
    Srgb,
    Linear,
    DisplayP3,
    DisplayP3Linear,
    A98,
    ProPhoto,
    Rec2020,
    Xyz50,
    Xyz65,
    Hsl,
    Hwb,
    Lab,
    Lch,
    Oklab,
    Oklch,
}

#[derive(Clone, Copy, Debug)]
struct Shade {
    space: Space,
    parts: [f32; 3],
    alpha: f32,
}

type Grid = [[f64; 3]; 3];

const SRGB: Grid = [
    [
        0.412_390_799_265_959_5,
        0.357_584_339_383_877_96,
        0.180_480_788_401_834_3,
    ],
    [
        0.212_639_005_871_510_36,
        0.715_168_678_767_755_9,
        0.072_192_315_360_733_7,
    ],
    [
        0.019_330_818_715_591_85,
        0.119_194_779_794_625_99,
        0.950_532_152_249_660_6,
    ],
];
const TO_SRGB: Grid = [
    [
        3.240_969_941_904_521_4,
        -1.537_383_177_570_093_5,
        -0.498_610_760_293,
    ],
    [
        -0.969_243_636_280_879_8,
        1.875_967_501_507_720_7,
        0.041_555_057_407_175_61,
    ],
    [
        0.055_630_079_696_993_61,
        -0.203_976_958_888_976_57,
        1.056_971_514_242_878_6,
    ],
];
const P3: Grid = [
    [
        0.486_570_948_648_216_2,
        0.265_667_693_169_093,
        0.198_217_285_234_362_5,
    ],
    [
        0.228_974_564_069_748_8,
        0.691_738_521_836_506_4,
        0.079_286_914_093_744_97,
    ],
    [0.0, 0.045_113_381_858_902_64, 1.043_944_368_900_976],
];
const TO_P3: Grid = [
    [
        2.493_496_911_941_425,
        -0.931_383_617_919_123_9,
        -0.402_710_784_450_716_84,
    ],
    [
        -0.829_488_969_561_574_7,
        1.762_664_060_318_346_3,
        0.023_624_685_841_943_577,
    ],
    [
        0.035_845_830_243_784_47,
        -0.076_172_389_268_041_82,
        0.956_884_524_007_687_2,
    ],
];
const A98: Grid = [
    [
        0.576_669_042_910_130_5,
        0.185_558_237_906_546_3,
        0.188_228_646_234_995_02,
    ],
    [
        0.297_344_975_250_536_05,
        0.627_363_566_255_466,
        0.075_291_458_493_997_9,
    ],
    [
        0.027_031_361_386_412_34,
        0.070_688_852_535_827_23,
        0.991_337_536_837_639,
    ],
];
const TO_A98: Grid = [
    [
        2.041_587_903_810_747,
        -0.565_006_974_278_86,
        -0.344_731_350_778_329_56,
    ],
    [
        -0.969_243_636_280_879_6,
        1.875_967_501_507_720_2,
        0.041_555_057_407_175_59,
    ],
    [
        0.013_444_280_632_031_142,
        -0.118_362_392_231_018_38,
        1.015_174_994_391_204_6,
    ],
];
const PRO_PHOTO: Grid = [
    [
        0.797_766_645_224_646_7,
        0.135_181_297_402_530_9,
        0.031_347_738_395_258_89,
    ],
    [
        0.288_071_128_229_293_4,
        0.711_835_234_241_873_1,
        0.000_093_637_528_833_587_2,
    ],
    [0.0, 0.0, 0.825_104_602_510_460_3],
];
const TO_PRO_PHOTO: Grid = [
    [
        1.345_786_885_837_187_2,
        -0.255_572_080_709_640_3,
        -0.051_101_863_177_404_88,
    ],
    [
        -0.544_630_701_200_217_6,
        1.508_247_742_843_746,
        0.020_530_274_489_446_9,
    ],
    [0.0, 0.0, 1.211_967_545_638_945_3],
];
const REC_2020: Grid = [
    [
        0.636_958_048_301_291,
        0.144_616_903_586_208_38,
        0.168_880_975_164_172_05,
    ],
    [
        0.262_700_212_011_267,
        0.677_998_071_518_871_1,
        0.059_301_716_469_861_945,
    ],
    [0.0, 0.028_072_693_049_087_51, 1.060_985_057_710_791],
];
const TO_REC_2020: Grid = [
    [
        1.716_651_187_971_267_7,
        -0.355_670_783_776_392_4,
        -0.253_366_281_373_660,
    ],
    [
        -0.666_684_351_832_488_9,
        1.616_481_236_634_939,
        0.015_768_545_813_911_142,
    ],
    [
        0.017_639_857_445_310_91,
        -0.042_770_613_257_808_655,
        0.942_103_121_235_473_8,
    ],
];
const TO_D50: Grid = [
    [
        1.047_929_820_840_548_8,
        0.022_946_793_341_019_09,
        -0.050_192_229_543_135_57,
    ],
    [
        0.029_627_815_688_159_344,
        0.990_434_484_573_249,
        -0.017_073_825_029_385_14,
    ],
    [
        -0.009_243_058_152_591_178,
        0.015_055_144_896_577_895,
        0.751_874_289_958_008_1,
    ],
];
const TO_D65: Grid = [
    [
        0.955_473_452_704_218_2,
        -0.023_098_536_874_261_423,
        0.063_259_308_661_021_7,
    ],
    [
        -0.028_369_706_963_208_136,
        1.009_995_458_005_822_6,
        0.021_041_398_966_943_008,
    ],
    [
        0.012_314_001_688_319_9,
        -0.020_507_696_433_477_912,
        1.330_365_936_608_075_3,
    ],
];
const TO_CONES: Grid = [
    [
        0.819_022_437_996_703,
        0.361_906_260_052_890_4,
        -0.128_873_781_520_987_9,
    ],
    [
        0.032_983_653_932_388_5,
        0.929_286_861_586_343_4,
        0.036_144_666_350_642_4,
    ],
    [
        0.048_177_189_359_624_2,
        0.264_239_531_752_730_8,
        0.633_547_828_469_430_9,
    ],
];
const FROM_CONES: Grid = [
    [
        1.226_879_875_845_924_3,
        -0.557_814_994_460_217_1,
        0.281_391_045_665_964_7,
    ],
    [
        -0.040_575_745_214_800_8,
        1.112_286_803_280_317,
        -0.071_711_058_065_516_4,
    ],
    [
        -0.076_372_936_674_660_1,
        -0.421_493_332_402_243_2,
        1.586_924_019_836_781_6,
    ],
];
const TO_OKLAB: Grid = [
    [
        0.210_454_268_309_314,
        0.793_617_774_702_305_4,
        -0.004_072_043_011_619_3,
    ],
    [
        1.977_998_532_431_168_4,
        -2.428_592_242_048_58,
        0.450_593_709_617_411,
    ],
    [
        0.025_904_042_465_547_8,
        0.782_771_712_457_529_6,
        -0.808_675_754_923_077_4,
    ],
];
const FROM_OKLAB: Grid = [
    [1.0, 0.396_337_777_376_174_9, 0.215_803_757_309_913_6],
    [1.0, -0.105_561_345_815_658_6, -0.063_854_172_825_813_3],
    [1.0, -0.089_484_177_529_811_9, -1.291_485_548_019_409_2],
];
const WHITE_50: [f64; 3] = [0.964_295_676_429_567_6, 1.0, 0.825_104_602_510_460_2];

fn times(grid: &Grid, [x, y, z]: [f64; 3]) -> [f64; 3] {
    grid.map(|[one, two, three]| one * x + two * y + three * z)
}

fn bend(value: f64, change: impl Fn(f64) -> f64) -> f64 {
    change(value.abs()).copysign(value)
}

fn srgb_to_linear(value: f64) -> f64 {
    bend(value, |value| {
        if value <= 0.040_45 {
            value / 12.92
        } else {
            math::power((value + 0.055) / 1.055, 2.4)
        }
    })
}

fn linear_to_srgb(value: f64) -> f64 {
    bend(value, |value| {
        if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * math::power(value, 1.0 / 2.4) - 0.055
        }
    })
}

fn polar([lightness, across, up]: [f64; 3]) -> [f64; 3] {
    let chroma = math::hypotenuse(across, up);
    let hue = math::arc_tangent_of(up, across).to_degrees();
    [lightness, chroma, if hue < 0.0 { hue + 360.0 } else { hue }]
}

fn flat([lightness, chroma, hue]: [f64; 3]) -> [f64; 3] {
    let hue = hue.to_radians();
    [
        lightness,
        chroma * math::cosine(hue),
        chroma * math::sine(hue),
    ]
}

fn hsl_to_srgb([hue, strength, lightness]: [f64; 3]) -> [f64; 3] {
    let (strength, lightness) = (strength / 100.0, lightness / 100.0);
    let reach = strength * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|step: f64| {
        let turn = math::wrap(step + hue / 30.0, 12.0);
        lightness - reach * (turn - 3.0).min(9.0 - turn).clamp(-1.0, 1.0)
    })
}

fn srgb_to_hsl([red, green, blue]: [f64; 3]) -> [f64; 3] {
    let most = red.max(green).max(blue);
    let least = red.min(green).min(blue);
    let reach = most - least;
    let lightness = f64::midpoint(most, least);
    if reach < 1e-9 {
        return [0.0, 0.0, lightness * 100.0];
    }
    let strength = (most - lightness) / lightness.min(1.0 - lightness);
    let hue = if most == red {
        (green - blue) / reach
    } else if most == green {
        (blue - red) / reach + 2.0
    } else {
        (red - green) / reach + 4.0
    };
    let (hue, strength) = if strength < 0.0 {
        (hue + 3.0, -strength)
    } else {
        (hue, strength)
    };
    [
        math::wrap(hue * 60.0, 360.0),
        strength * 100.0,
        lightness * 100.0,
    ]
}

impl Space {
    fn read(name: &str) -> Option<Self> {
        Some(match &*name.to_ascii_lowercase() {
            "srgb" => Self::Srgb,
            "srgb-linear" => Self::Linear,
            "display-p3" => Self::DisplayP3,
            "display-p3-linear" => Self::DisplayP3Linear,
            "a98-rgb" => Self::A98,
            "prophoto-rgb" => Self::ProPhoto,
            "rec2020" => Self::Rec2020,
            "xyz" | "xyz-d65" => Self::Xyz65,
            "xyz-d50" => Self::Xyz50,
            "hsl" => Self::Hsl,
            "hwb" => Self::Hwb,
            "lab" => Self::Lab,
            "lch" => Self::Lch,
            "oklab" => Self::Oklab,
            "oklch" => Self::Oklch,
            _ => return None,
        })
    }

    const fn hue(self) -> Option<usize> {
        match self {
            Self::Hsl | Self::Hwb => Some(0),
            Self::Lch | Self::Oklch => Some(2),
            _ => None,
        }
    }

    const fn whole(self) -> [f32; 3] {
        match self {
            Self::Hsl | Self::Hwb => [360.0, 100.0, 100.0],
            Self::Lab => [100.0, 125.0, 125.0],
            Self::Lch => [100.0, 150.0, 360.0],
            Self::Oklab => [1.0, 0.4, 0.4],
            Self::Oklch => [1.0, 0.4, 360.0],
            _ => [1.0; 3],
        }
    }

    const fn letters(self) -> [&'static str; 3] {
        match self {
            Self::Xyz50 | Self::Xyz65 => ["x", "y", "z"],
            Self::Hsl => ["h", "s", "l"],
            Self::Hwb => ["h", "w", "b"],
            Self::Lab | Self::Oklab => ["l", "a", "b"],
            Self::Lch | Self::Oklch => ["l", "c", "h"],
            _ => ["r", "g", "b"],
        }
    }

    const fn roles(self) -> [u8; 3] {
        match self {
            Self::Hsl => *b"hcl",
            Self::Hwb => *b"hwk",
            Self::Lab | Self::Oklab => *b"luv",
            Self::Lch | Self::Oklch => *b"lch",
            _ => *b"rgb",
        }
    }

    fn to_xyz(self, parts: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Srgb => times(&SRGB, parts.map(srgb_to_linear)),
            Self::Linear => times(&SRGB, parts),
            Self::DisplayP3 => times(&P3, parts.map(srgb_to_linear)),
            Self::DisplayP3Linear => times(&P3, parts),
            Self::A98 => {
                let parts = parts.map(|part| bend(part, |part| math::power(part, 563.0 / 256.0)));
                times(&A98, parts)
            }
            Self::ProPhoto => {
                let parts = parts.map(|part| {
                    bend(part, |part| {
                        if part <= 16.0 / 512.0 {
                            part / 16.0
                        } else {
                            math::power(part, 1.8)
                        }
                    })
                });
                times(&TO_D65, times(&PRO_PHOTO, parts))
            }
            Self::Rec2020 => {
                let parts = parts.map(|part| bend(part, |part| math::power(part, 2.4)));
                times(&REC_2020, parts)
            }
            Self::Xyz50 => times(&TO_D65, parts),
            Self::Xyz65 => parts,
            Self::Hsl => Self::Srgb.to_xyz(hsl_to_srgb(parts)),
            Self::Hwb => {
                let [hue, white, black] = parts;
                let (white, black) = (white / 100.0, black / 100.0);
                let sum = white + black;
                if sum >= 1.0 {
                    return Self::Srgb.to_xyz([white / sum; 3]);
                }
                let pure = hsl_to_srgb([hue, 100.0, 50.0]);
                Self::Srgb.to_xyz(pure.map(|part| part * (1.0 - sum) + white))
            }
            Self::Lab => {
                let [lightness, across, up] = parts;
                let middle = (lightness + 16.0) / 116.0;
                let sides = [middle + across / 500.0, middle, middle - up / 200.0];
                let mut index = 0;
                let xyz = sides.map(|side| {
                    let cube = side * side * side;
                    let value = if cube > 216.0 / 24_389.0 {
                        cube
                    } else {
                        (116.0 * side - 16.0) * 27.0 / 24_389.0
                    };
                    index += 1;
                    value * WHITE_50[index - 1]
                });
                times(&TO_D65, xyz)
            }
            Self::Lch => Self::Lab.to_xyz(flat(parts)),
            Self::Oklab => {
                let cones = times(&FROM_OKLAB, parts).map(|part| part * part * part);
                times(&FROM_CONES, cones)
            }
            Self::Oklch => Self::Oklab.to_xyz(flat(parts)),
        }
    }

    fn of_xyz(self, xyz: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Srgb => times(&TO_SRGB, xyz).map(linear_to_srgb),
            Self::Linear => times(&TO_SRGB, xyz),
            Self::DisplayP3 => times(&TO_P3, xyz).map(linear_to_srgb),
            Self::DisplayP3Linear => times(&TO_P3, xyz),
            Self::A98 => {
                times(&TO_A98, xyz).map(|part| bend(part, |part| math::power(part, 256.0 / 563.0)))
            }
            Self::ProPhoto => times(&TO_PRO_PHOTO, times(&TO_D50, xyz)).map(|part| {
                bend(part, |part| {
                    if part >= 1.0 / 512.0 {
                        math::power(part, 1.0 / 1.8)
                    } else {
                        part * 16.0
                    }
                })
            }),
            Self::Rec2020 => {
                times(&TO_REC_2020, xyz).map(|part| bend(part, |part| math::power(part, 1.0 / 2.4)))
            }
            Self::Xyz50 => times(&TO_D50, xyz),
            Self::Xyz65 => xyz,
            Self::Hsl => srgb_to_hsl(Self::Srgb.of_xyz(xyz)),
            Self::Hwb => {
                let srgb = Self::Srgb.of_xyz(xyz);
                let [red, green, blue] = srgb;
                let white = red.min(green).min(blue);
                let black = 1.0 - red.max(green).max(blue);
                [srgb_to_hsl(srgb)[0], white * 100.0, black * 100.0]
            }
            Self::Lab => {
                let mut index = 0;
                let [x, y, z] = times(&TO_D50, xyz).map(|part| {
                    index += 1;
                    let part = part / WHITE_50[index - 1];
                    if part > 216.0 / 24_389.0 {
                        math::cube_root(part)
                    } else {
                        (part * 24_389.0 / 27.0 + 16.0) / 116.0
                    }
                });
                [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
            }
            Self::Lch => polar(Self::Lab.of_xyz(xyz)),
            Self::Oklab => times(&TO_OKLAB, times(&TO_CONES, xyz).map(math::cube_root)),
            Self::Oklch => polar(Self::Oklab.of_xyz(xyz)),
        }
    }
}

const fn or_zero(value: f32) -> f32 {
    if value.is_nan() { 0.0 } else { value }
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn to_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Shade {
    fn of(color: Rgba) -> Self {
        let part = |value: u8| f32::from(value) / 255.0;
        Self {
            space: Space::Srgb,
            parts: [color.red, color.green, color.blue].map(part),
            alpha: part(color.alpha),
        }
    }

    #[expect(clippy::cast_possible_truncation)]
    fn within(self, space: Space) -> Self {
        if self.space == space {
            return self;
        }
        let xyz = self
            .space
            .to_xyz(self.parts.map(|part| f64::from(or_zero(part))));
        let mut parts = space.of_xyz(xyz).map(|part| part as f32);
        let whole = space.whole();
        if let Some(hue) = space.hue() {
            let is_gray = match space {
                Space::Hwb => parts[1] + parts[2] >= 99.99,
                _ => parts[1].abs() < whole[1] * 1e-4,
            };
            if is_gray {
                parts[hue] = f32::NAN;
            }
        }
        for (role, part) in self.space.roles().into_iter().zip(self.parts) {
            let same = space.roles().into_iter().position(|other| other == role);
            if let Some(index) = same.filter(|_| part.is_nan()) {
                parts[index] = f32::NAN;
            }
        }
        Self {
            space,
            parts,
            alpha: self.alpha,
        }
    }

    fn rgba(self) -> Rgba {
        let [red, green, blue] = self
            .within(Space::Srgb)
            .parts
            .map(|part| to_byte(or_zero(part)));
        Rgba {
            red,
            green,
            blue,
            alpha: to_byte(or_zero(self.alpha)),
        }
    }
}

impl Palette {
    #[must_use]
    pub const fn new(current: Rgba, is_dark: bool) -> Self {
        Self {
            current,
            is_dark,
            used: Cell::new(false),
        }
    }

    fn current(&self) -> Rgba {
        self.used.set(true);
        self.current
    }
}

impl Color {
    pub const BLACK: Self = Self::Plain(Rgba::from_hex(0xFF00_0000));
    pub const CLEAR: Self = Self::Plain(Rgba::CLEAR);

    pub fn read(cursor: &mut Cursor<'_>) -> Option<Self> {
        let mut ahead = *cursor;
        ahead.skip_spaces();
        let start = ahead.place();
        if cursor.eat_word("currentcolor") {
            return Some(Self::Current);
        }
        let palette = Palette::new(Rgba::CLEAR, false);
        let color = cursor.attempt(|cursor| shade(cursor, &palette, DEEPEST))?;
        if palette.used.get() {
            return Some(Self::Later(Rc::from(cursor.since(start))));
        }
        Some(Self::Plain(color.rgba()))
    }

    #[must_use]
    pub fn resolve(&self, palette: &Palette) -> Rgba {
        match self {
            Self::Plain(color) => *color,
            Self::Current => palette.current,
            Self::Later(source) => {
                shade(&mut Cursor::new(source), palette, DEEPEST).map_or(Rgba::CLEAR, Shade::rgba)
            }
        }
    }
}

#[must_use]
pub fn legacy(text: &str) -> Option<Rgba> {
    let text = text.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("transparent") {
        return None;
    }
    if let Some(value) = names::color(text) {
        return Some(Rgba::from_hex(value));
    }
    if let Some(digits) = text.strip_prefix('#')
        && digits.len() == 3
        && let Some(color) = hex(digits)
    {
        return Some(color);
    }
    let digits: String = text
        .strip_prefix('#')
        .unwrap_or(text)
        .chars()
        .take(128)
        .map(|letter| {
            if letter.is_ascii_hexdigit() {
                letter
            } else {
                '0'
            }
        })
        .collect();
    let part = digits.len().div_ceil(3).max(1);
    let parts = [0, 1, 2].map(|index| {
        let part_text: String = digits
            .chars()
            .chain(core::iter::repeat('0'))
            .skip(index * part)
            .take(part)
            .collect();
        part_text
    });
    let longest = part.min(8);
    let parts = parts.map(|text| String::from(text.get(part - longest..).unwrap_or_default()));
    let zeros = |text: &String| text.bytes().take_while(|digit| *digit == b'0').count();
    let skip = parts.iter().map(zeros).min().unwrap_or(0);
    let skip = skip.min(longest.saturating_sub(2));
    let [red, green, blue] = parts.map(|text| {
        let text = text.get(skip..(skip + 2).min(longest)).unwrap_or_default();
        u8::from_str_radix(text, 16).unwrap_or(0)
    });
    Some(Rgba {
        red,
        green,
        blue,
        alpha: 255,
    })
}

fn hex(digits: &str) -> Option<Rgba> {
    let value = digits
        .bytes()
        .all(|digit| digit.is_ascii_hexdigit())
        .then(|| u32::from_str_radix(digits, 16).ok())??;
    let spread = |value: u32, at: u32| ((value >> at) & 0xF) * 0x11;
    let wide = match digits.len() {
        3 => 0xFF | spread(value, 8) << 24 | spread(value, 4) << 16 | spread(value, 0) << 8,
        4 => {
            spread(value, 0)
                | spread(value, 12) << 24
                | spread(value, 8) << 16
                | spread(value, 4) << 8
        }
        6 => value << 8 | 0xFF,
        8 => value,
        _ => return None,
    };
    Some(Rgba::from_hex(wide.rotate_right(8)))
}

fn shade(cursor: &mut Cursor<'_>, palette: &Palette, depth: u8) -> Option<Shade> {
    let depth = depth.checked_sub(1)?;
    match cursor.solid()? {
        Token::Hash(digits, _) => hex(&digits).map(Shade::of),
        Token::Word(word) => {
            if word.eq_ignore_ascii_case("currentcolor") {
                return Some(Shade::of(palette.current()));
            }
            if word.eq_ignore_ascii_case("transparent") {
                return Some(Shade::of(Rgba::CLEAR));
            }
            if let Some(value) = names::color(&word) {
                return Some(Shade::of(Rgba::from_hex(value)));
            }
            let (light, dark) = names::system_color(&word)?;
            if light != dark {
                palette.used.set(true);
            }
            let value = if palette.is_dark { dark } else { light };
            Some(Shade::of(Rgba::from_hex(value)))
        }
        Token::Function(name) => {
            let mut inside = cursor.inside('(');
            let found = function(&name.to_ascii_lowercase(), &mut inside, palette, depth)?;
            inside.is_finished().then_some(found)
        }
        _ => None,
    }
}

fn function(name: &str, inside: &mut Cursor<'_>, palette: &Palette, depth: u8) -> Option<Shade> {
    match name {
        "light-dark" => {
            palette.used.set(true);
            let light = shade(inside, palette, depth)?;
            inside.eat(',').then_some(())?;
            let dark = shade(inside, palette, depth)?;
            return Some(if palette.is_dark { dark } else { light });
        }
        "alpha" => {
            inside.eat_word("from").then_some(())?;
            let from = shade(inside, palette, depth)?;
            let alpha = if inside.eat('/') {
                channel(inside, 1.0, false, Some(&from))?.0
            } else {
                from.alpha
            };
            let alpha = or_zero(alpha).clamp(0.0, 1.0);
            return Some(Shade { alpha, ..from });
        }
        "color-mix" => return mix(inside, palette, depth),
        "contrast-color" => {
            let color = shade(inside, palette, depth)?;
            let bright = color.within(Space::Xyz65).parts[1];
            let is_bright = or_zero(bright) > 0.179;
            return Some(Shade::of(Rgba::from_hex(if is_bright {
                0xFF00_0000
            } else {
                0xFFFF_FFFF
            })));
        }
        _ => {}
    }
    let from = inside
        .eat_word("from")
        .then(|| shade(inside, palette, depth));
    let from = match from {
        Some(from) => Some(from?),
        None => None,
    };
    let space = match name {
        "rgb" | "rgba" => Space::Srgb,
        "hsl" | "hsla" => Space::Hsl,
        "color" => Space::read(&inside.word()?).filter(|space| {
            !matches!(
                space,
                Space::Hsl | Space::Hwb | Space::Lab | Space::Lch | Space::Oklab | Space::Oklch
            )
        })?,
        "hwb" | "lab" | "lch" | "oklab" | "oklch" => Space::read(name)?,
        _ => return None,
    };
    let is_bytes = name.starts_with("rgb");
    let from = from.map(|from| {
        let mut from = from.within(space);
        from.parts = from.parts.map(or_zero);
        if is_bytes {
            from.parts = from.parts.map(|part| part * 255.0);
        }
        from
    });
    channels(inside, space, is_bytes, from)
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Part {
    Number,
    Share,
    Angle,
    None,
}

fn channel(
    cursor: &mut Cursor<'_>,
    whole: f32,
    is_hue: bool,
    from: Option<&Shade>,
) -> Option<(f32, Part)> {
    if cursor.eat_word("none") {
        return Some((f32::NAN, Part::None));
    }
    if let Some(from) = from {
        let mut ahead = *cursor;
        if let Some(word) = ahead.word() {
            *cursor = ahead;
            return Some((named(from, &word)?, Part::Number));
        }
        let mut ahead = *cursor;
        if let Some(Token::Function(name)) = ahead.solid()
            && calc::is_math(&name)
        {
            let source = replaced(from, ahead.inside('('))?;
            *cursor = ahead;
            let (found, kind) = calc::read(&name, Cursor::new(&source))?;
            let value = or_zero(found.value(&Scale::PLAIN, whole));
            return Some(match kind {
                Kind::Number | Kind::Share => (value, Part::Number),
                Kind::Angle if is_hue => (value, Part::Angle),
                _ => return None,
            });
        }
    }
    let (amount, kind) = Amount::read(cursor)?;
    Some(match kind {
        Kind::Number => (amount.px(&Scale::PLAIN), Part::Number),
        Kind::Share if !is_hue => (amount.at(&Scale::PLAIN, whole), Part::Share),
        Kind::Angle if is_hue => (amount.px(&Scale::PLAIN), Part::Angle),
        _ => return None,
    })
}

fn named(from: &Shade, word: &str) -> Option<f32> {
    if word.eq_ignore_ascii_case("alpha") {
        return Some(or_zero(from.alpha));
    }
    let letters = from.space.letters();
    let index = letters
        .iter()
        .position(|letter| letter.eq_ignore_ascii_case(word))?;
    Some(from.parts[index])
}

fn replaced(from: &Shade, mut inside: Cursor<'_>) -> Option<String> {
    use core::fmt::Write as _;
    let mut source = String::new();
    let mut start = inside.place();
    while let Some(token) = inside.token() {
        if let Token::Word(word) = token
            && let Some(value) = named(from, &word)
        {
            write!(source, "({value})").ok()?;
        } else {
            source.push_str(inside.since(start));
        }
        start = inside.place();
    }
    Some(source)
}

fn channels(
    inside: &mut Cursor<'_>,
    space: Space,
    is_bytes: bool,
    from: Option<Shade>,
) -> Option<Shade> {
    let whole = if is_bytes { [255.0; 3] } else { space.whole() };
    let mut parts = [0.0; 3];
    let mut kinds = [Part::None; 3];
    let mut has_commas = false;
    for index in 0..3 {
        if index == 1 {
            has_commas = from.is_none() && (is_bytes || space == Space::Hsl) && inside.eat(',');
        } else if index == 2 && has_commas {
            inside.eat(',').then_some(())?;
        }
        let is_hue = space.hue() == Some(index);
        (parts[index], kinds[index]) = channel(inside, whole[index], is_hue, from.as_ref())?;
    }
    if has_commas {
        let [first, second, third] = kinds;
        let is_allowed = if is_bytes {
            first == second && second == third
        } else {
            second == Part::Share && third == Part::Share
        };
        if !is_allowed || kinds.contains(&Part::None) {
            return None;
        }
    }
    let has_alpha = if has_commas {
        inside.eat(',')
    } else {
        inside.eat('/')
    };
    let alpha = if has_alpha {
        let (alpha, kind) = channel(inside, 1.0, false, from.as_ref())?;
        if has_commas && kind == Part::None {
            return None;
        }
        alpha
    } else {
        from.map_or(1.0, |from| from.alpha)
    };
    if is_bytes {
        let scaled = parts.map(|part| part / 255.0);
        parts = if from.is_some() {
            scaled
        } else {
            scaled.map(|part| {
                if part.is_nan() {
                    part
                } else {
                    part.clamp(0.0, 1.0)
                }
            })
        };
    }
    let at_least = |part: f32| if part < 0.0 { 0.0 } else { part };
    match space {
        Space::Hsl => parts[1] = at_least(parts[1]),
        Space::Lab | Space::Lch | Space::Oklab | Space::Oklch => {
            if !parts[0].is_nan() {
                parts[0] = parts[0].clamp(0.0, whole[0]);
            }
            if space.hue().is_some() {
                parts[1] = at_least(parts[1]);
            }
        }
        _ => {}
    }
    Some(Shade {
        space,
        parts,
        alpha: if alpha.is_nan() {
            alpha
        } else {
            alpha.clamp(0.0, 1.0)
        },
    })
}

#[derive(Clone, Copy)]
enum Way {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

fn mix(inside: &mut Cursor<'_>, palette: &Palette, depth: u8) -> Option<Shade> {
    let mut space = Space::Oklab;
    let mut way = Way::Shorter;
    if inside.eat_word("in") {
        space = Space::read(&inside.word()?)?;
        let found = [
            ("shorter", Way::Shorter),
            ("longer", Way::Longer),
            ("increasing", Way::Increasing),
            ("decreasing", Way::Decreasing),
        ]
        .into_iter()
        .find(|(word, _)| inside.eat_word(word));
        if let Some((_, found)) = found {
            space.hue()?;
            way = found;
            inside.eat_word("hue").then_some(())?;
        }
        inside.eat(',').then_some(())?;
    }
    let share = |cursor: &mut Cursor<'_>| {
        let amount = Amount::of_kind(cursor, &[Kind::Share])?;
        let is_allowed = !matches!(amount, Amount::Plain(value, Unit::Percent) if !(0.0..=100.0).contains(&value));
        Some(is_allowed.then(|| amount.at(&Scale::PLAIN, 1.0).clamp(0.0, 1.0)))
    };
    let mut sides = Vec::new();
    for mut side in inside.by_commas() {
        let before = share(&mut side);
        let color = shade(&mut side, palette, depth)?;
        let share = match before.or_else(|| share(&mut side)) {
            Some(share) => Some(share?),
            None => None,
        };
        side.is_finished().then_some(())?;
        sides.push((color.within(space), share));
    }
    *inside = Cursor::new("");
    let stated: f32 = sides.iter().filter_map(|(_, share)| *share).sum();
    let open = sides.iter().filter(|(_, share)| share.is_none()).count();
    let rest = (1.0 - stated).max(0.0) / to_f32(open.max(1));
    let sum = if open > 0 { stated.max(1.0) } else { stated };
    let mut mixed: Option<Shade> = None;
    let mut before = 0.0;
    for (color, share) in &sides {
        let share = if stated > 0.0 || open > 0 {
            share.unwrap_or(rest)
        } else {
            1.0
        };
        before += share;
        let part = if before > 0.0 { share / before } else { 0.5 };
        mixed = Some(mixed.map_or(*color, |mixed| blend(mixed, *color, part, way)));
    }
    let mut mixed = mixed?;
    mixed.alpha *= sum.min(1.0);
    Some(mixed)
}

#[expect(clippy::cast_precision_loss)]
const fn to_f32(count: usize) -> f32 {
    count as f32
}

fn blend(mut one: Shade, mut two: Shade, share: f32, way: Way) -> Shade {
    let space = one.space;
    for index in 0..3 {
        if one.parts[index].is_nan() {
            one.parts[index] = two.parts[index];
        } else if two.parts[index].is_nan() {
            two.parts[index] = one.parts[index];
        }
    }
    if one.alpha.is_nan() {
        one.alpha = two.alpha;
    } else if two.alpha.is_nan() {
        two.alpha = one.alpha;
    }
    let between = |from: f32, to: f32| from + (to - from) * share;
    let alpha = between(one.alpha, two.alpha);
    let solid = or_zero(alpha);
    let mut parts = [0.0; 3];
    for index in 0..3 {
        let (from, mut to) = (one.parts[index], two.parts[index]);
        parts[index] = if space.hue() == Some(index) {
            let gap = (to - from) % 360.0;
            let gap = if gap < 0.0 { gap + 360.0 } else { gap };
            to = from
                + match way {
                    Way::Shorter if gap > 180.0 => gap - 360.0,
                    Way::Longer if gap == 0.0 => 360.0,
                    Way::Longer if gap > 0.0 && gap < 180.0 => gap - 360.0,
                    Way::Decreasing if gap > 0.0 => gap - 360.0,
                    _ => gap,
                };
            between(from, to)
        } else if solid > 0.0 {
            between(from * or_zero(one.alpha), to * or_zero(two.alpha)) / solid
        } else if one.alpha.is_nan() {
            between(from, to)
        } else {
            0.0
        };
    }
    Shade {
        space,
        parts,
        alpha,
    }
}

#[must_use]
pub fn between(one: Rgba, two: Rgba, share: f32) -> Rgba {
    blend(Shade::of(one), Shade::of(two), share, Way::Shorter).rgba()
}
