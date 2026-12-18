#[path = "editor_view.rs"]
mod view;

use std::time::{Duration, Instant};

use eframe::egui::{self, Context};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use uuid::Uuid;
use windows_sys::Win32::Foundation::HWND;

use crate::ProfileStore;
use crate::desktop::{Action, Desktop};
use crate::editor_controls::{self as controls, GameDraft};
use crate::model::{MAX_PROFILES, Profile, Profiles, Shape, limit_name, parse_exe, same_exe};
use crate::win32;

const SAVE_DELAY: Duration = Duration::from_millis(350);
#[derive(PartialEq, Eq)]
enum Tab {
    Shape,
    Position,
    Game,
}

pub struct Editor {
    desktop: Desktop,
    store: ProfileStore,
    profiles: Profiles,
    hwnd: HWND,
    tab: Tab,
    code: String,
    hex: String,
    draft: GameDraft,
    preview: Option<(Shape, f64, f64, egui::TextureHandle)>,
    feedback: (&'static str, bool),
    code_error: Option<String>,
    save_at: Option<Instant>,
    is_dirty: bool,
    is_startup: bool,
    is_deleting: bool,
    is_exiting: bool,
}

impl Editor {
    pub fn new(
        creation: &eframe::CreationContext<'_>,
        store: ProfileStore,
        mut profiles: Profiles,
        desktop: Desktop,
        load_feedback: &'static str,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let RawWindowHandle::Win32(handle) = creation.window_handle()?.as_raw() else {
            return Err("Mira Libre requiere una ventana Win32".into());
        };
        let hwnd = handle.hwnd.get() as HWND;
        desktop.attach(hwnd, creation.egui_ctx.clone());
        controls::install_theme(&creation.egui_ctx);
        if let Some(index) = profiles.selected_index() {
            profiles.selected_id = profiles.games[index].id;
        }
        let mut editor = Self {
            desktop,
            store,
            profiles,
            hwnd,
            tab: Tab::Shape,
            code: String::new(),
            hex: String::new(),
            draft: GameDraft::default(),
            preview: None,
            feedback: (load_feedback, !load_feedback.is_empty()),
            code_error: None,
            save_at: None,
            is_dirty: false,
            is_startup: false,
            is_deleting: false,
            is_exiting: false,
        };
        match win32::startup_enabled() {
            Ok(is_enabled) => editor.is_startup = is_enabled,
            Err(error) => {
                eprintln!("Inicio con Windows: {error}");
            }
        }
        editor.sync_editor();
        Ok(editor)
    }

    fn profile(&self) -> Option<&Profile> {
        self.profiles
            .selected_index()
            .map(|index| &self.profiles.games[index])
    }

    fn sync_editor(&mut self) {
        if let Some(index) = self.profiles.selected_index() {
            let profile = &self.profiles.games[index];
            self.draft.sync(profile);
            self.hex = format!("#{}", profile.shape.hex);
        }
        self.code.clear();
        self.code_error = None;
    }

    fn set_feedback(&mut self, message: &'static str, is_error: bool) {
        self.feedback = (message, is_error);
        self.code_error = None;
    }

    fn changed(&mut self) {
        self.desktop.update_profiles(&self.profiles.games);
        self.is_dirty = true;
        self.save_at = Some(Instant::now() + SAVE_DELAY);
    }

    fn flush(&mut self) -> bool {
        self.save_at = None;
        if !self.is_dirty {
            return true;
        }
        match self.store.save(&self.profiles) {
            Ok(()) => {
                self.is_dirty = false;
                true
            }
            Err(error) => {
                eprintln!("Guardar perfiles: {error}");
                self.set_feedback("No se pudieron guardar los cambios del perfil.", true);
                false
            }
        }
    }

    fn select(&mut self, id: Uuid) {
        if id != self.profiles.selected_id {
            self.commit_game();
            self.profiles.selected_id = id;
            self.sync_editor();
            self.changed();
        }
    }

    fn add_profile(&mut self) {
        if self.profiles.games.len() >= MAX_PROFILES {
            self.set_feedback("Se alcanzó el límite de perfiles.", true);
            return;
        }
        self.commit_game();
        let profile = Profile::default();
        self.profiles.selected_id = profile.id;
        self.profiles.games.push(profile);
        self.sync_editor();
        self.tab = Tab::Game;
        self.changed();
    }

    fn remove_profile(&mut self) {
        let Some(index) = self.profiles.selected_index() else {
            return;
        };
        self.profiles.games.remove(index);
        self.profiles.selected_id = self
            .profiles
            .games
            .get(index)
            .or_else(|| self.profiles.games.last())
            .map_or(Uuid::nil(), |profile| profile.id);
        self.sync_editor();
        self.changed();
        self.set_feedback("Perfil eliminado.", false);
    }

    fn startup(&mut self, is_enabled: bool) {
        match win32::set_startup(is_enabled) {
            Ok(()) => {
                self.is_startup = is_enabled;
                self.set_feedback(
                    if is_enabled {
                        "Mira Libre iniciará en la bandeja."
                    } else {
                        "Inicio con Windows desactivado."
                    },
                    false,
                );
            }
            Err(error) => {
                eprintln!("Inicio con Windows: {error}");
                self.set_feedback("No se pudo cambiar el inicio con Windows.", true);
            }
        }
    }

    fn enable_profile(&mut self, index: usize, is_enabled: bool) {
        self.commit_game();
        let executable = &self.profiles.games[index].executable;
        if is_enabled && (executable.is_empty() || self.is_used(index, executable)) {
            self.set_feedback(
                "Configura un ejecutable que no esté habilitado en otro perfil.",
                true,
            );
            return;
        }
        self.profiles.games[index].is_enabled = is_enabled;
    }

    fn is_used(&self, index: usize, exe: &str) -> bool {
        self.profiles
            .games
            .iter()
            .enumerate()
            .any(|(position, profile)| {
                position != index && profile.is_enabled && same_exe(&profile.executable, exe)
            })
    }

    fn commit_game(&mut self) {
        let Some(index) = self.profiles.selected_index() else {
            return;
        };
        let previous = self.profiles.games[index].clone();
        let name = limit_name(&self.draft.name);
        let executable = parse_exe(&self.draft.executable).map(str::to_owned);
        if name.is_empty() {
            self.set_feedback("Escribe un nombre para el perfil.", true);
        } else if let Some(exe) = executable {
            if previous.is_enabled && !exe.is_empty() && self.is_used(index, &exe) {
                self.set_feedback("Ese ejecutable ya está habilitado en otro perfil.", true);
            } else {
                let profile = &mut self.profiles.games[index];
                profile.name = name;
                profile.is_enabled &= !exe.is_empty();
                profile.executable = exe;
            }
        } else {
            self.set_feedback(
                "Escribe solo el nombre del ejecutable con extensión .exe.",
                true,
            );
        }
        self.draft.sync(&self.profiles.games[index]);
        if previous != self.profiles.games[index] {
            self.changed();
        }
    }

    fn apply_shape(&mut self, index: usize, shape: Shape) {
        self.hex = format!("#{}", shape.hex);
        self.profiles.games[index].shape = shape;
        self.changed();
    }

    fn request_exit(&mut self, ctx: &Context) {
        self.commit_game();
        if self.flush() {
            self.is_exiting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        }
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let actions: Vec<_> = self.desktop.actions().collect();
        for action in actions {
            match action {
                Action::Open => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                Action::Exit => self.request_exit(ctx),
            }
        }

        let status = self.desktop.status();
        if ctx.input(|input| input.viewport().close_requested()) && !self.is_exiting {
            self.commit_game();
            if status.has_tray || !self.flush() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if status.has_tray && self.flush() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
            }
        }

        self.draw(ctx, &status);
        if let Some(at) = self.save_at {
            let remaining = at.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.flush();
            } else {
                ctx.request_repaint_after(remaining);
            }
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.flush();
    }
}
