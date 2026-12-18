use super::{Editor, Tab};
use crate::desktop::Status;
use crate::editor_controls::{self as controls, ACCENT, BASE, BORDER, ERROR, MUTED};
use crate::model::Shape;
use crate::{render, valorant, win32};
use eframe::egui::{self, Color32, Context, RichText, Sense, Stroke, Ui, Vec2};

const PROFILE_WIDTH: f32 = 213.0;
const INSPECTOR_WIDTH: f32 = 322.0;
const GRID_STEP: usize = 24;
const PREVIEW_MIN_HEIGHT: f32 = 165.0;
const PREVIEW_MAX_HEIGHT: f32 = 355.0;

impl Editor {
    pub(super) fn draw(&mut self, ctx: &Context, status: &Status) {
        egui::TopBottomPanel::top("barra")
            .frame(controls::panel(13))
            .show(ctx, |ui| self.toolbar(ui, status));
        egui::TopBottomPanel::bottom("estado")
            .frame(controls::panel(9))
            .show(ctx, |ui| {
                let (message, is_error) = self.feedback;
                let text = self.code_error.as_deref().unwrap_or(message);
                let color = if is_error || self.code_error.is_some() {
                    ERROR
                } else {
                    MUTED
                };
                ui.colored_label(
                    color,
                    if text.is_empty() {
                        "Superposición para juegos en ventana o sin bordes."
                    } else {
                        text
                    },
                );
            });
        egui::SidePanel::left("perfiles")
            .exact_width(PROFILE_WIDTH)
            .resizable(false)
            .frame(controls::panel(12))
            .show(ctx, |ui| self.profile_panel(ui, status));
        egui::SidePanel::right("ajustes")
            .exact_width(INSPECTOR_WIDTH)
            .resizable(false)
            .frame(controls::panel(12))
            .show(ctx, |ui| self.inspector(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BASE).inner_margin(14))
            .show(ctx, |ui| self.central(ui));
        self.delete_confirmation(ctx);
    }

    fn toolbar(&mut self, ui: &mut Ui, status: &Status) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Mira Libre").size(24.0));
            ui.separator();
            controls::overlay_status(ui, status);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Salir").clicked() {
                    self.request_exit(ui.ctx());
                }
                let pause = if status.is_paused {
                    "Reanudar mira"
                } else {
                    "Pausar mira"
                };
                if ui.button(pause).clicked() {
                    self.desktop.toggle_pause();
                }
                let test = if status.is_testing {
                    "Detener prueba"
                } else {
                    "Probar en escritorio"
                };
                if ui
                    .add_enabled(self.profile().is_some(), egui::Button::new(test))
                    .clicked()
                    && let Some(profile) = self.profile()
                {
                    self.desktop.toggle_test(profile.id);
                }
            });
        });
    }

    fn profile_panel(&mut self, ui: &mut Ui, status: &Status) {
        ui.heading("Perfiles de juego");
        if ui.button("+ Agregar juego").clicked() {
            self.add_profile();
        }
        ui.separator();
        let height = (ui.available_height() - 90.0).max(90.0);
        let mut selection = None;
        egui::ScrollArea::vertical()
            .id_salt("perfiles")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for profile in &self.profiles.games {
                    if controls::profile_entry(ui, profile, self.profiles.selected_id) {
                        selection = Some(profile.id);
                    }
                }
            });
        if let Some(id) = selection {
            self.select(id);
        }

        ui.separator();
        let mut is_startup = self.is_startup;
        if ui
            .checkbox(&mut is_startup, "Iniciar con Windows")
            .changed()
        {
            self.startup(is_startup);
        }
        let hotkey = if status.has_hotkey {
            "Ctrl + Alt + F8 · Pausar / reanudar"
        } else {
            "Ctrl + Alt + F8 no está disponible."
        };
        ui.label(RichText::new(hotkey).small().color(MUTED));
        if !status.has_tray {
            ui.colored_label(ERROR, "Bandeja no disponible.");
        }
    }

    fn inspector(&mut self, ui: &mut Ui) {
        let Some(index) = self.profiles.selected_index() else {
            return;
        };
        let previous = self.profiles.games[index].clone();
        ui.heading(&previous.name);
        let mut is_enabled = previous.is_enabled;
        if ui
            .checkbox(&mut is_enabled, "Mostrar en este juego")
            .changed()
        {
            self.enable_profile(index, is_enabled);
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let was_game = self.tab == Tab::Game;
            ui.selectable_value(&mut self.tab, Tab::Shape, "Forma");
            ui.selectable_value(&mut self.tab, Tab::Position, "Posición");
            ui.selectable_value(&mut self.tab, Tab::Game, "Juego");
            if was_game && self.tab != Tab::Game {
                self.commit_game();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("editor")
            .show(ui, |ui| match self.tab {
                Tab::Shape => self.edit_shape(ui, index),
                Tab::Position => controls::position_controls(ui, &mut self.profiles.games[index]),
                Tab::Game => self.edit_game(ui),
            });
        if self.profiles.games[index] != previous {
            self.changed();
        }
    }

    fn edit_shape(&mut self, ui: &mut Ui, index: usize) {
        if controls::shape_controls(ui, &mut self.profiles.games[index].shape, &mut self.hex) {
            self.set_feedback("Usa un color hexadecimal de seis dígitos.", true);
        }
    }

    fn edit_game(&mut self, ui: &mut Ui) {
        let action = controls::game_controls(ui, &mut self.draft);
        if action.debe_buscar {
            match win32::browse_exe(self.hwnd) {
                Ok(Some(executable)) => self.draft.executable = executable,
                Ok(None) => {}
                Err(error) => {
                    eprintln!("Elegir ejecutable: {error}");
                    self.set_feedback("No se pudo abrir el selector de archivos.", true);
                    return;
                }
            }
        }
        if action.debe_guardar || action.debe_buscar {
            self.commit_game();
        }
        self.is_deleting |= action.debe_eliminar;
    }

    fn central(&mut self, ui: &mut Ui) {
        let Some(index) = self.profiles.selected_index() else {
            ui.heading("Agrega un juego para editar una mira.");
            return;
        };
        ui.heading("Vista previa");
        self.draw_preview(ui, index);
        ui.horizontal_wrapped(|ui| {
            for (name, factory) in [
                ("Compacta", Shape::compact as fn() -> Shape),
                ("Punto", Shape::dot),
                ("Amplia", Shape::wide),
            ] {
                if ui.button(name).clicked() {
                    self.apply_shape(index, factory());
                }
            }
        });
        ui.separator();
        let action = controls::code_controls(ui, &mut self.code);
        if action.debe_importar {
            match valorant::import(&self.code) {
                Ok(shape) => {
                    self.apply_shape(index, shape);
                    self.set_feedback("Mira principal importada.", false);
                }
                Err(error) => self.code_error = Some(error),
            }
        }
        if action.debe_copiar {
            ui.ctx()
                .copy_text(valorant::export(&self.profiles.games[index].shape));
            self.set_feedback("Código de la mira principal copiado.", false);
        }
    }

    fn draw_preview(&mut self, ui: &mut Ui, index: usize) {
        let profile = &self.profiles.games[index];
        let needs_texture = self
            .preview
            .as_ref()
            .is_none_or(|(shape, scale, opacity, _)| {
                shape != &profile.shape || *scale != profile.scale || *opacity != profile.opacity
            });
        if needs_texture {
            let image = render::preview(profile);
            let texture =
                ui.ctx()
                    .load_texture("vista previa", image, egui::TextureOptions::LINEAR);
            self.preview = Some((
                profile.shape.clone(),
                profile.scale,
                profile.opacity,
                texture,
            ));
        }
        let height = (ui.available_height() * 0.6).clamp(PREVIEW_MIN_HEIGHT, PREVIEW_MAX_HEIGHT);
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, Color32::from_rgb(13, 23, 37));
        preview_grid(&painter, rect);
        if let Some((_, _, _, texture)) = &self.preview {
            let size = texture.size_vec2();
            let scale = (rect.width() / size.x).min(rect.height() / size.y);
            let image_rect = egui::Rect::from_center_size(rect.center(), size * scale);
            painter.image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }

    fn delete_confirmation(&mut self, ctx: &Context) {
        if !self.is_deleting {
            return;
        }
        let name = self
            .profile()
            .map_or("", |profile| &profile.name)
            .to_owned();
        let response = egui::Modal::new(egui::Id::new("eliminar-perfil")).show(ctx, |ui| {
            ui.heading("Eliminar perfil");
            ui.label(format!("¿Eliminar el perfil «{name}»?"));
            ui.horizontal(|ui| {
                if ui.button("Cancelar").clicked() {
                    self.is_deleting = false;
                }
                if ui.button(RichText::new("Eliminar").color(ERROR)).clicked() {
                    self.remove_profile();
                    self.is_deleting = false;
                }
            });
        });
        if response.should_close() {
            self.is_deleting = false;
        }
    }
}

fn preview_grid(painter: &egui::Painter, rect: egui::Rect) {
    let center = rect.center();
    let grid = Stroke::new(1.0_f32, Color32::from_rgb(26, 42, 57));
    let axis = Stroke::new(1.0_f32, BORDER);
    for x in (0..(rect.width() / 2.0) as usize).step_by(GRID_STEP) {
        painter.vline(center.x - x as f32, rect.y_range(), grid);
        painter.vline(center.x + x as f32, rect.y_range(), grid);
    }
    for y in (0..(rect.height() / 2.0) as usize).step_by(GRID_STEP) {
        painter.hline(rect.x_range(), center.y - y as f32, grid);
        painter.hline(rect.x_range(), center.y + y as f32, grid);
    }
    painter.hline(rect.x_range(), center.y, axis);
    painter.vline(
        center.x,
        rect.y_range(),
        Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.32)),
    );
}
