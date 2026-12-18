use std::collections::HashSet;

use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

pub const MAX_PROFILE_NAME: usize = 36;
pub const MAX_EXE_NAME: usize = 128;
pub const MAX_PROFILES: usize = 64;
pub const MAX_LINE_THICKNESS: i32 = 10;
pub const MAX_DOT_THICKNESS: i32 = 6;
pub const MAX_OUTLINE_THICKNESS: i32 = 6;
pub const MIN_SCALE: f64 = 0.5;
pub const MAX_SCALE: f64 = 3.0;
pub const MAX_OFFSET: i32 = 200;

#[derive(Clone, Copy)]
pub struct LineLimits {
    pub length: i32,
    pub gap: i32,
}

pub const INNER_LIMITS: LineLimits = LineLimits {
    length: 20,
    gap: 20,
};
pub const OUTER_LIMITS: LineLimits = LineLimits {
    length: 10,
    gap: 40,
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Lines {
    pub is_visible: bool,
    pub length: i32,
    pub vertical_length: i32,
    pub is_independent: bool,
    pub thickness: i32,
    pub gap: i32,
    pub opacity: f64,
}

impl Default for Lines {
    fn default() -> Self {
        Self::new(6, 3, 0.8)
    }
}

impl Lines {
    fn new(length: i32, gap: i32, opacity: f64) -> Self {
        Self {
            is_visible: true,
            length,
            vertical_length: length,
            is_independent: false,
            thickness: 2,
            gap,
            opacity,
        }
    }

    fn outer() -> Self {
        Self::new(2, 10, 0.35)
    }

    pub fn vertical_length(self) -> i32 {
        if self.is_independent {
            self.vertical_length
        } else {
            self.length
        }
    }

    fn normalize(&mut self, limits: LineLimits) {
        self.length = self.length.clamp(0, limits.length);
        self.vertical_length = self.vertical_length.clamp(0, limits.length);
        self.thickness = self.thickness.clamp(0, MAX_LINE_THICKNESS);
        self.gap = self.gap.clamp(0, limits.gap);
        self.opacity = opacity(self.opacity);
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Shape {
    #[serde(deserialize_with = "null_default")]
    pub hex: String,
    pub has_outline: bool,
    pub outline_thickness: i32,
    pub outline_opacity: f64,
    pub has_dot: bool,
    pub dot_thickness: i32,
    pub dot_opacity: f64,
    #[serde(deserialize_with = "null_default")]
    pub inner: Lines,
    #[serde(deserialize_with = "null_outer")]
    pub outer: Lines,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            hex: "FFFFFF".into(),
            has_outline: true,
            outline_thickness: 1,
            outline_opacity: 0.5,
            has_dot: false,
            dot_thickness: 2,
            dot_opacity: 1.0,
            inner: Lines::default(),
            outer: Lines::outer(),
        }
    }
}

fn null_default<'de, D, T>(input: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(input)?.unwrap_or_default())
}

fn null_outer<'de, D: Deserializer<'de>>(input: D) -> Result<Lines, D::Error> {
    Ok(Option::<Lines>::deserialize(input)?.unwrap_or_else(Lines::outer))
}

fn null_shape<'de, D: Deserializer<'de>>(input: D) -> Result<Shape, D::Error> {
    Ok(Option::<Shape>::deserialize(input)?.unwrap_or_else(Shape::compact))
}

impl Shape {
    pub fn compact() -> Self {
        Self {
            hex: "00F5D4".into(),
            has_outline: false,
            inner: Lines::new(4, 3, 1.0),
            outer: Lines {
                is_visible: false,
                ..Lines::outer()
            },
            ..Self::default()
        }
    }

    pub fn dot() -> Self {
        let mut shape = Self::compact();
        shape.hex = "D5FF64".into();
        shape.has_dot = true;
        shape.has_outline = true;
        shape.dot_thickness = 3;
        shape.inner.is_visible = false;
        shape
    }

    pub fn wide() -> Self {
        Self {
            hex: "FFFFFF".into(),
            has_outline: true,
            inner: Lines::new(8, 5, 1.0),
            ..Self::compact()
        }
    }

    pub fn normalize(&mut self) {
        self.hex = parse_hex(&self.hex).unwrap_or_else(|| "FFFFFF".into());
        self.outline_thickness = self.outline_thickness.clamp(1, MAX_OUTLINE_THICKNESS);
        self.outline_opacity = opacity(self.outline_opacity);
        self.dot_thickness = self.dot_thickness.clamp(1, MAX_DOT_THICKNESS);
        self.dot_opacity = opacity(self.dot_opacity);
        self.inner.normalize(INNER_LIMITS);
        self.outer.normalize(OUTER_LIMITS);
    }

    pub fn rgb(&self) -> [u8; 3] {
        let number = u32::from_str_radix(&self.hex, 16).unwrap_or(0xFF_FF_FF);
        let [_, red, green, blue] = number.to_be_bytes();
        [red, green, blue]
    }
}

pub fn parse_hex(value: &str) -> Option<String> {
    let digits = value.trim().trim_start_matches('#');
    (digits.len() == 6 && digits.bytes().all(|ch| ch.is_ascii_hexdigit()))
        .then(|| digits.to_ascii_uppercase())
}

fn opacity(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Profile {
    pub id: Uuid,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub executable: String,
    pub is_enabled: bool,
    #[serde(deserialize_with = "null_shape")]
    pub shape: Shape,
    pub scale: f64,
    pub opacity: f64,
    pub offset_x: i32,
    pub offset_y: i32,
}

impl Default for Profile {
    fn default() -> Self {
        Self::named("Juego nuevo", "", Shape::compact())
    }
}

impl Profile {
    fn named(name: &str, executable: &str, shape: Shape) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            executable: executable.into(),
            is_enabled: false,
            shape,
            scale: 1.0,
            opacity: 1.0,
            offset_x: 0,
            offset_y: 0,
        }
    }

    pub fn defaults() -> Vec<Self> {
        vec![
            Self::named("ROB RUN", "ROB RUN.exe", Shape::compact()),
            Self::named("Rust", "RustClient.exe", Shape::dot()),
            Self::named(
                "Fortnite",
                "FortniteClient-Win64-Shipping.exe",
                Shape::wide(),
            ),
        ]
    }

    pub fn reset_position(&mut self) {
        self.scale = 1.0;
        self.opacity = 1.0;
        self.offset_x = 0;
        self.offset_y = 0;
    }

    pub fn matches(&self, executable: &str) -> bool {
        self.is_enabled && !executable.is_empty() && same_exe(&self.executable, executable)
    }

    fn normalize(&mut self) -> bool {
        self.name = limit_name(&self.name);
        self.executable = parse_exe(&self.executable).unwrap_or_default().into();
        self.is_enabled &= !self.executable.is_empty();
        self.shape.normalize();
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(MIN_SCALE, MAX_SCALE)
        } else {
            1.0
        };
        self.opacity = opacity(self.opacity);
        self.offset_x = self.offset_x.clamp(-MAX_OFFSET, MAX_OFFSET);
        self.offset_y = self.offset_y.clamp(-MAX_OFFSET, MAX_OFFSET);
        !self.name.is_empty()
    }
}

pub fn limit_name(value: &str) -> String {
    let mut units = 0;
    value
        .trim()
        .chars()
        .take_while(|ch| {
            units += ch.len_utf16();
            units <= MAX_PROFILE_NAME
        })
        .collect()
}

pub fn parse_exe(value: &str) -> Option<&str> {
    let executable = value.trim();
    if executable.is_empty() {
        return Some(executable);
    }
    let invalid = executable
        .chars()
        .any(|c| c < ' ' || "<>:\"/\\|?*".contains(c));
    let has_extension = executable
        .rsplit_once('.')
        .is_some_and(|(base, ext)| !base.is_empty() && ext.eq_ignore_ascii_case("exe"));
    (!invalid && has_extension && executable.encode_utf16().count() <= MAX_EXE_NAME)
        .then_some(executable)
}

pub fn same_exe(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right) || left.to_lowercase() == right.to_lowercase()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Profiles {
    pub selected_id: Uuid,
    #[serde(deserialize_with = "read_games")]
    pub games: Vec<Profile>,
}

fn read_games<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<Profile>, D::Error> {
    let games = Option::<Vec<Option<Profile>>>::deserialize(input)?.unwrap_or_default();
    Ok(games.into_iter().take(MAX_PROFILES).flatten().collect())
}

impl Default for Profiles {
    fn default() -> Self {
        Self {
            selected_id: Uuid::nil(),
            games: Vec::new(),
        }
    }
}

impl Profiles {
    pub fn initial() -> Self {
        Self {
            games: Profile::defaults(),
            ..Self::default()
        }
    }

    pub fn normalize(&mut self) {
        let mut ids = HashSet::new();
        let mut executables = HashSet::new();
        self.games.retain_mut(|profile| {
            if !profile.normalize() {
                return false;
            }
            if profile.id.is_nil() || !ids.insert(profile.id) {
                profile.id = Uuid::new_v4();
                ids.insert(profile.id);
            }
            if profile.is_enabled && !executables.insert(profile.executable.to_lowercase()) {
                profile.is_enabled = false;
            }
            true
        });
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.games
            .iter()
            .position(|profile| profile.id == self.selected_id)
            .or_else(|| (!self.games.is_empty()).then_some(0))
    }
}
