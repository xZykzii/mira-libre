use std::collections::{HashMap, HashSet};
use std::fmt::Display;
use std::fmt::Write as _;

use crate::model::{
    INNER_LIMITS, LineLimits, Lines, MAX_DOT_THICKNESS, MAX_LINE_THICKNESS, MAX_OUTLINE_THICKNESS,
    OUTER_LIMITS, Shape, parse_hex,
};

pub const MAX_CODE_LENGTH: usize = 4096;
const SECTIONS: [&str; 3] = ["P", "A", "S"];
const PALETTE: [&str; 8] = [
    "FFFFFF", "00FF00", "7FFF00", "DFFF00", "FFFF00", "00FFFF", "FF00FF", "FF0000",
];
const INVALID_CODE: &str = "Pega un código de Valorant que empiece con 0 y contenga la sección P.";

pub fn import(input: &str) -> Result<Shape, String> {
    let fields = Primary::read(input).ok_or(INVALID_CODE)?;
    let defaults = Shape::default();
    let index = fields.integer("c", 0, PALETTE.len() as i32)? as usize;
    let hex = match PALETTE.get(index) {
        Some(hex) => (*hex).into(),
        None => fields.custom_hex()?,
    };
    let mut shape = Shape {
        hex,
        has_outline: fields.flag("h", defaults.has_outline)?,
        outline_thickness: fields.integer(
            "t",
            defaults.outline_thickness,
            MAX_OUTLINE_THICKNESS,
        )?,
        outline_opacity: fields.number("o", defaults.outline_opacity, 1.0, false)?,
        has_dot: fields.flag("d", defaults.has_dot)?,
        dot_thickness: fields.integer("z", defaults.dot_thickness, MAX_DOT_THICKNESS)?,
        dot_opacity: fields.number("a", defaults.dot_opacity, 1.0, false)?,
        inner: fields.lines("0", defaults.inner, INNER_LIMITS)?,
        outer: fields.lines("1", defaults.outer, OUTER_LIMITS)?,
    };
    shape.normalize();
    Ok(shape)
}

struct Primary<'a>(HashMap<&'a str, &'a str>);

impl<'a> Primary<'a> {
    fn read(input: &'a str) -> Option<Self> {
        if input.len() > MAX_CODE_LENGTH {
            return None;
        }
        let mut tokens = input.trim().trim_end_matches(';').split(';').map(str::trim);
        if tokens.next()? != "0" {
            return None;
        }

        let mut fields = HashMap::new();
        let mut sections = HashSet::new();
        let mut section = "";
        while let Some(key) = tokens.next() {
            if SECTIONS.contains(&key) {
                if !sections.insert(key) {
                    return None;
                }
                section = key;
                continue;
            }

            let value = tokens.next()?;
            if key.is_empty() || value.is_empty() || SECTIONS.contains(&value) {
                return None;
            }
            if section == "P" && fields.insert(key, value).is_some() {
                return None;
            }
        }

        sections.contains("P").then_some(Self(fields))
    }

    fn custom_hex(&self) -> Result<String, String> {
        let digits = self
            .0
            .get("u")
            .copied()
            .unwrap_or_default()
            .trim_start_matches('#');
        let rgb = if digits.len() == 8 && digits.bytes().all(|ch| ch.is_ascii_hexdigit()) {
            &digits[..6]
        } else {
            digits
        };
        parse_hex(rgb).ok_or_else(|| "El código tiene un color personalizado inválido.".into())
    }

    fn lines(&self, prefix: &str, defaults: Lines, limits: LineLimits) -> Result<Lines, String> {
        let key = |suffix| format!("{prefix}{suffix}");
        Ok(Lines {
            is_visible: self.flag(&key("b"), defaults.is_visible)?,
            length: self.integer(&key("l"), defaults.length, limits.length)?,
            vertical_length: self.integer(&key("v"), defaults.vertical_length, limits.length)?,
            is_independent: self.flag(&key("g"), defaults.is_independent)?,
            thickness: self.integer(&key("t"), defaults.thickness, MAX_LINE_THICKNESS)?,
            gap: self.integer(&key("o"), defaults.gap, limits.gap)?,
            opacity: self.number(&key("a"), defaults.opacity, 1.0, false)?,
        })
    }

    fn number(&self, key: &str, fallback: f64, max: f64, is_integer: bool) -> Result<f64, String> {
        let Some(value) = self.0.get(key) else {
            return Ok(fallback);
        };
        if value.bytes().all(|ch| ch.is_ascii_digit() || ch == b'.')
            && let Ok(number) = value.parse::<f64>()
            && (0.0..=max).contains(&number)
            && (!is_integer || number.fract() == 0.0)
        {
            return Ok(number);
        }
        Err(format!("El valor «{key}» del código está fuera de rango."))
    }

    fn integer(&self, key: &str, fallback: i32, max: i32) -> Result<i32, String> {
        Ok(self.number(key, f64::from(fallback), f64::from(max), true)? as i32)
    }

    fn flag(&self, key: &str, is_on: bool) -> Result<bool, String> {
        Ok(self.integer(key, i32::from(is_on), 1)? == 1)
    }
}

pub fn export(shape: &Shape) -> String {
    let mut code = String::from("0;P");
    let color = PALETTE
        .iter()
        .position(|&hex| hex == shape.hex)
        .unwrap_or(PALETTE.len());
    add(&mut code, "c", color);
    if color == PALETTE.len() {
        write!(code, ";u;{}FF;b;1", shape.hex).expect("escribir en memoria");
    }

    add(&mut code, "h", u8::from(shape.has_outline));
    add(&mut code, "t", shape.outline_thickness);
    add(&mut code, "o", decimal(shape.outline_opacity));
    add(&mut code, "d", u8::from(shape.has_dot));
    add(&mut code, "z", shape.dot_thickness);
    add(&mut code, "a", decimal(shape.dot_opacity));
    add(&mut code, "f", 0);
    write_lines(&mut code, "0", shape.inner);
    write_lines(&mut code, "1", shape.outer);
    code
}

fn write_lines(code: &mut String, prefix: &str, lines: Lines) {
    let key = |suffix| format!("{prefix}{suffix}");
    add(code, &key("b"), u8::from(lines.is_visible));
    add(code, &key("l"), lines.length);
    add(code, &key("v"), lines.vertical_length);
    add(code, &key("g"), u8::from(lines.is_independent));
    add(code, &key("t"), lines.thickness);
    add(code, &key("o"), lines.gap);
    add(code, &key("a"), decimal(lines.opacity));
    add(code, &key("m"), 0);
    add(code, &key("f"), 0);
}

fn add(code: &mut String, key: &str, value: impl Display) {
    write!(code, ";{key};{value}").expect("escribir en memoria");
}

fn decimal(value: f64) -> String {
    format!("{value:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_conservan_la_forma_al_exportar_e_importar() {
        for shape in [Shape::compact(), Shape::dot(), Shape::wide()] {
            let code = export(&shape);
            assert_eq!(import(&code), Ok(shape));
        }
    }

    #[test]
    fn importa_color_y_largo_vertical_solo_de_la_mira_principal() {
        let input = "0;s;1;P;c;8;u;af30b2FF;0l;4;0g;1;0v;7;0a;.75;A;c;2;S;c;3;";
        let shape = import(input).unwrap();
        assert_eq!(shape.hex, "AF30B2");
        assert_eq!(shape.inner.length, 4);
        assert_eq!(shape.inner.vertical_length(), 7);
        assert_eq!(shape.inner.opacity, 0.75);
        assert_eq!(import(&export(&shape)), Ok(shape));
    }

    #[test]
    fn rechaza_duplicados_campos_sin_valor_y_rangos_invalidos() {
        for input in [
            "0;A;c;2",
            "0;P;c;1;c;2",
            "0;P;c;1;P",
            "0;P;c;",
            "0;P;c;A",
            "0;P;0b;2",
            "0;P;0l;1.5",
            "0;P;0a;NaN",
            "0;P;1o;41",
            "0;P;c;8;u;f00",
        ] {
            assert!(import(input).is_err(), "{input}");
        }
        assert!(import(&"0;P;".repeat(MAX_CODE_LENGTH)).is_err());
    }
}
