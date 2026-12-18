use eframe::egui::{self, Color32, Frame, RichText, Slider, Stroke, TextEdit, Ui, Vec2};
use uuid::Uuid;

use crate::desktop::Status;
use crate::model::{self, LineLimits, Lines, Profile, Shape};
use crate::valorant::MAX_CODE_LENGTH;

pub const ACCENT: Color32 = Color32::from_rgb(89, 235, 215);
pub const PANEL: Color32 = Color32::from_rgb(18, 28, 42);
pub const BASE: Color32 = Color32::from_rgb(11, 18, 29);
pub const TEXT: Color32 = Color32::from_rgb(232, 241, 249);
pub const MUTED: Color32 = Color32::from_rgb(163, 183, 201);
pub const BORDER: Color32 = Color32::from_rgb(49, 69, 87);
pub const ERROR: Color32 = Color32::from_rgb(255, 184, 126);
const PALETTE: [(&str, &str); 7] = [
    ("Blanco", "FFFFFF"),
    ("Verde", "00FF00"),
    ("Cian", "00FFFF"),
    ("Lima", "D5FF64"),
    ("Amarillo", "FFFF00"),
    ("Rosa", "FF6CAE"),
    ("Rojo", "FF5555"),
];
const PERCENT: f64 = 100.0;
const PERCENT_STEP: f64 = 5.0;
const SWATCH: f32 = 22.0;
const HEX_LENGTH: usize = 7;

pub fn install_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.panel_fill = BASE;
    style.visuals.window_fill = PANEL;
    style.visuals.extreme_bg_color = Color32::from_rgb(8, 14, 23);
    style.visuals.faint_bg_color = PANEL;
    style.visuals.selection.bg_fill = Color32::from_rgb(19, 76, 74);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(31, 47, 65);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(40, 67, 85);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(25, 83, 82);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    ctx.set_style(style);
}

pub fn panel(margin: i8) -> Frame {
    Frame::new()
        .fill(PANEL)
        .inner_margin(margin)
        .stroke(Stroke::new(1.0_f32, BORDER))
}

pub fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).strong().color(BASE)).fill(ACCENT)
}

pub fn overlay_status(ui: &mut Ui, status: &Status) {
    let is_waiting = status.is_paused || status.overlay.starts_with("No se pudo");
    let tone = if is_waiting { ERROR } else { ACCENT };
    ui.colored_label(tone, &status.overlay);
}

pub fn profile_entry(ui: &mut Ui, profile: &Profile, selected: Uuid) -> bool {
    let mut clicked = false;
    Frame::new()
        .fill(if profile.id == selected {
            Color32::from_rgb(22, 57, 67)
        } else {
            PANEL
        })
        .corner_radius(5)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let name = RichText::new(&profile.name).strong();
            clicked = ui
                .selectable_label(profile.id == selected, name)
                .on_hover_text(&profile.name)
                .clicked();
            let label = if profile.executable.is_empty() {
                "Sin ejecutable"
            } else {
                &profile.executable
            };
            ui.add(egui::Label::new(RichText::new(label).small().color(MUTED)).truncate())
                .on_hover_text(label);
            if profile.is_enabled {
                ui.label(RichText::new("Habilitado").small().color(ACCENT));
            }
        });
    clicked
}

pub struct CodeAction {
    pub debe_importar: bool,
    pub debe_copiar: bool,
}

pub fn code_controls(ui: &mut Ui, code: &mut String) -> CodeAction {
    ui.add_space(5.0);
    let label = ui.label(RichText::new("Código de mira de Valorant").strong());
    let response = ui
        .add(
            TextEdit::singleline(code)
                .id_salt("codigo-valorant")
                .hint_text("Pega tu código")
                .char_limit(MAX_CODE_LENGTH)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
    let mut debe_importar =
        response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    let mut debe_copiar = false;
    ui.horizontal_wrapped(|ui| {
        debe_importar |= ui.add(primary("Importar código")).clicked();
        debe_copiar = ui.button("Copiar código").clicked();
    });
    CodeAction {
        debe_importar,
        debe_copiar,
    }
}

pub fn shape_controls(ui: &mut Ui, shape: &mut Shape, hex: &mut String) -> bool {
    let mut has_invalid_color = false;
    ui.label(RichText::new("Color de la mira").strong());
    ui.horizontal_wrapped(|ui| {
        for (name, color) in PALETTE {
            let rgb = u32::from_str_radix(color, 16).expect("color de la paleta");
            let [_, r, g, b] = rgb.to_be_bytes();
            let swatch = egui::Button::new("")
                .fill(Color32::from_rgb(r, g, b))
                .min_size(Vec2::splat(SWATCH))
                .selected(shape.hex == color);
            if ui.add(swatch).on_hover_text(name).clicked() {
                shape.hex = color.into();
                *hex = format!("#{color}");
            }
        }
    });
    let response = ui.add(
        TextEdit::singleline(hex)
            .id_salt("color-hexadecimal")
            .char_limit(HEX_LENGTH)
            .desired_width(95.0),
    );
    if response.changed() || response.lost_focus() {
        if let Some(parsed) = model::parse_hex(hex) {
            shape.hex = parsed;
        } else if response.lost_focus() {
            has_invalid_color = true;
        }
        if response.lost_focus() {
            *hex = format!("#{}", shape.hex);
        }
    }

    ui.separator();
    ui.checkbox(&mut shape.has_outline, "Contorno");
    integer(
        ui,
        &mut shape.outline_thickness,
        1,
        model::MAX_OUTLINE_THICKNESS,
        "Grosor de contorno",
    );
    percent(
        ui,
        &mut shape.outline_opacity,
        0.0,
        1.0,
        "Opacidad del contorno",
    );
    ui.separator();
    ui.checkbox(&mut shape.has_dot, "Punto central");
    integer(
        ui,
        &mut shape.dot_thickness,
        1,
        model::MAX_DOT_THICKNESS,
        "Tamaño del punto",
    );
    percent(ui, &mut shape.dot_opacity, 0.0, 1.0, "Opacidad del punto");
    ui.separator();
    line_controls(ui, &mut shape.inner, "Líneas internas", model::INNER_LIMITS);
    line_controls(ui, &mut shape.outer, "Líneas externas", model::OUTER_LIMITS);
    has_invalid_color
}

fn line_controls(ui: &mut Ui, lines: &mut Lines, title: &str, limits: LineLimits) {
    egui::CollapsingHeader::new(title).show(ui, |ui| {
        ui.checkbox(&mut lines.is_visible, "Mostrar líneas");
        integer(ui, &mut lines.length, 0, limits.length, "Largo horizontal");
        ui.checkbox(&mut lines.is_independent, "Largo vertical independiente");
        ui.add_enabled_ui(lines.is_independent, |ui| {
            integer(
                ui,
                &mut lines.vertical_length,
                0,
                limits.length,
                "Largo vertical",
            );
        });
        integer(
            ui,
            &mut lines.thickness,
            0,
            model::MAX_LINE_THICKNESS,
            "Grosor",
        );
        integer(ui, &mut lines.gap, 0, limits.gap, "Separación");
        percent(ui, &mut lines.opacity, 0.0, 1.0, "Opacidad");
    });
}

pub fn position_controls(ui: &mut Ui, profile: &mut Profile) {
    percent(
        ui,
        &mut profile.scale,
        model::MIN_SCALE,
        model::MAX_SCALE,
        "Escala",
    );
    percent(ui, &mut profile.opacity, 0.0, 1.0, "Opacidad general");
    integer(
        ui,
        &mut profile.offset_x,
        -model::MAX_OFFSET,
        model::MAX_OFFSET,
        "Desplazamiento horizontal",
    );
    integer(
        ui,
        &mut profile.offset_y,
        -model::MAX_OFFSET,
        model::MAX_OFFSET,
        "Desplazamiento vertical",
    );
    ui.add_space(6.0);
    if ui.button("Restablecer posición").clicked() {
        profile.reset_position();
    }
}

fn integer(ui: &mut Ui, value: &mut i32, min: i32, max: i32, label: &str) {
    ui.label(label);
    ui.add(Slider::new(value, min..=max).suffix(" px"));
}

fn percent(ui: &mut Ui, value: &mut f64, min: f64, max: f64, label: &str) {
    ui.label(label);
    let mut amount = *value * PERCENT;
    let slider = Slider::new(&mut amount, min * PERCENT..=max * PERCENT)
        .step_by(PERCENT_STEP)
        .suffix("%")
        .fixed_decimals(0);
    if ui.add(slider).changed() {
        *value = amount / PERCENT;
    }
}

#[derive(Default)]
pub struct GameDraft {
    pub name: String,
    pub executable: String,
}

impl GameDraft {
    pub fn sync(&mut self, profile: &Profile) {
        self.name.clone_from(&profile.name);
        self.executable.clone_from(&profile.executable);
    }
}

#[derive(Default)]
pub struct GameAction {
    pub debe_guardar: bool,
    pub debe_buscar: bool,
    pub debe_eliminar: bool,
}

pub fn game_controls(ui: &mut Ui, draft: &mut GameDraft) -> GameAction {
    let name_label = ui.label("Nombre del perfil");
    let name = ui
        .add(
            TextEdit::singleline(&mut draft.name)
                .id_salt("nombre-del-perfil")
                .desired_width(f32::INFINITY)
                .char_limit(model::MAX_PROFILE_NAME),
        )
        .labelled_by(name_label.id);
    let exe_label = ui.label("Ejecutable del juego");
    let executable = ui
        .add(
            TextEdit::singleline(&mut draft.executable)
                .id_salt("ejecutable-del-juego")
                .hint_text("Ejemplo.exe")
                .desired_width(f32::INFINITY)
                .char_limit(model::MAX_EXE_NAME),
        )
        .labelled_by(exe_label.id);
    let debe_buscar = ui.button("Elegir archivo .exe…").clicked();
    ui.add_space(8.0);
    ui.separator();
    let debe_eliminar = ui
        .button(RichText::new("Eliminar perfil").color(ERROR))
        .clicked();
    GameAction {
        debe_guardar: name.lost_focus() || executable.lost_focus(),
        debe_buscar,
        debe_eliminar,
    }
}
