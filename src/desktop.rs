use std::io;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use uuid::Uuid;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::model::Profile;
use crate::render::Overlay;
use crate::win32::{
    MENU_EXIT, MENU_OPEN, MSG_TASKBAR, MSG_TRAY, SHOW_MENU, client_center, executable_name,
    foreground, tray_host, tray_info, tray_menu, work_center,
};

const TIMER_ID: usize = 1;
const HOTKEY_ID: i32 = 1;

const MSG_REFRESH: u32 = WM_APP + 2;
const POLL_MS: u32 = 90;
const TEST_TIME: Duration = Duration::from_secs(8);
const TRAY_RETRY: Duration = Duration::from_secs(1);
const TRAY_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub struct Status {
    pub overlay: String,
    pub is_paused: bool,
    pub is_testing: bool,
    pub has_hotkey: bool,
    pub has_tray: bool,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            overlay: "Preparando superposición".into(),
            is_paused: false,
            is_testing: false,
            has_hotkey: false,
            has_tray: false,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    Open,
    Exit,
}

struct Test {
    id: Uuid,
    center: [i32; 2],
    until: Instant,
}

struct State {
    profile_list: Vec<Profile>,
    panel: usize,
    test: Option<Test>,
    status: Status,
    context: Option<egui::Context>,
}

type Shared = Arc<Mutex<State>>;

pub struct Desktop {
    shared: Shared,
    host: usize,
    actions: mpsc::Receiver<Action>,
    worker: Option<JoinHandle<()>>,
}

impl Desktop {
    pub fn start(profile_list: Vec<Profile>) -> io::Result<Self> {
        let shared = Arc::new(Mutex::new(State {
            profile_list,
            panel: 0,
            test: None,
            status: Status::default(),
            context: None,
        }));
        let worker_state = Arc::clone(&shared);
        let (ready, startup) = mpsc::sync_channel(1);
        let (send, actions) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("Mira Libre Win32".into())
            .spawn(move || run(worker_state, ready, send))?;
        let host = startup.recv().map_err(io::Error::other)??;
        Ok(Self {
            shared,
            host,
            actions,
            worker: Some(worker),
        })
    }

    pub fn wait_to_open(&self) -> bool {
        matches!(self.actions.recv(), Ok(Action::Open))
    }

    pub fn attach(&self, panel: HWND, context: egui::Context) {
        let mut state = self.shared.lock().unwrap();
        state.panel = panel as usize;
        state.context = Some(context);
    }

    pub fn actions(&self) -> impl Iterator<Item = Action> + '_ {
        self.actions.try_iter()
    }

    pub fn status(&self) -> Status {
        self.shared.lock().unwrap().status.clone()
    }

    pub fn update_profiles(&self, profiles: &[Profile]) {
        self.shared.lock().unwrap().profile_list = profiles.to_vec();
        self.refresh();
    }

    pub fn toggle_pause(&self) {
        toggle_pause(&self.shared);
        self.refresh();
    }

    pub fn toggle_test(&self, id: Uuid) {
        let mut state = self.shared.lock().unwrap();
        if state.test.take().is_none()
            && let Some(center) = work_center(state.panel as HWND)
        {
            state.test = Some(Test {
                id,
                center,
                until: Instant::now() + TEST_TIME,
            });
        }
        self.refresh();
    }

    fn refresh(&self) {
        unsafe { PostMessageW(self.host as HWND, MSG_REFRESH, 0, 0) };
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe { PostMessageW(self.host as HWND, WM_CLOSE, 0, 0) };
        if let Some(worker) = self.worker.take()
            && let Err(error) = worker.join()
        {
            eprintln!("Hilo de escritorio: {error:?}");
        }
    }
}

fn toggle_pause(shared: &Shared) {
    let mut state = shared.lock().unwrap();
    state.status.is_paused = !state.status.is_paused;
    state.test = None;
    repaint(&state);
}

fn repaint(state: &State) {
    if let Some(context) = &state.context {
        context.request_repaint();
    }
}

struct Native {
    host: HWND,
    overlay: Overlay,
    tray: NOTIFYICONDATAW,
    has_tray: bool,
    has_hotkey: bool,
    last_try: Instant,
    fallback_at: Option<Instant>,
    last_owner: (HWND, u32),
    last_exe: String,
    has_render_error: bool,
}

impl Native {
    fn create() -> io::Result<Self> {
        let overlay = Overlay::new()?;
        let host = tray_host()?;
        let now = Instant::now();
        let mut native = Self {
            host,
            overlay,
            tray: tray_info(host),
            has_tray: false,
            has_hotkey: false,
            last_try: now,
            fallback_at: Some(now + TRAY_TIMEOUT),
            last_owner: (null_mut(), 0),
            last_exe: String::new(),
            has_render_error: false,
        };
        unsafe {
            native.has_hotkey = RegisterHotKey(
                host,
                HOTKEY_ID,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                u32::from(VK_F8),
            ) != 0;
            if SetTimer(host, TIMER_ID, POLL_MS, None) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        native.install_tray();
        Ok(native)
    }

    fn install_tray(&mut self) {
        self.last_try = Instant::now();
        self.has_tray = unsafe { Shell_NotifyIconW(NIM_ADD, &self.tray) } != 0;
        if self.has_tray {
            unsafe { Shell_NotifyIconW(NIM_SETVERSION, &self.tray) };
            self.fallback_at = None;
        }
    }

    fn tick(&mut self, shared: &Shared, actions: &mpsc::Sender<Action>) {
        let now = Instant::now();
        if !self.has_tray && now.duration_since(self.last_try) >= TRAY_RETRY {
            self.install_tray();
        }
        if self.fallback_at.is_some_and(|at| now >= at) {
            self.fallback_at = None;
            send_action(shared, actions, Action::Open);
        }

        let mut state = shared.lock().unwrap();
        let (label, is_testing) = self.update_overlay(&mut state, now);
        if state.status.overlay != label
            || state.status.is_testing != is_testing
            || state.status.has_tray != self.has_tray
            || state.status.has_hotkey != self.has_hotkey
        {
            state.status.overlay = label;
            state.status.is_testing = is_testing;
            state.status.has_tray = self.has_tray;
            state.status.has_hotkey = self.has_hotkey;
            repaint(&state);
        }
    }

    fn update_overlay(&mut self, state: &mut State, now: Instant) -> (String, bool) {
        if let Some(test) = &state.test
            && now < test.until
            && let Some(profile) = state.profile_list.iter().find(|p| p.id == test.id)
        {
            let remaining = (test.until - now).as_secs_f32().ceil();
            let label = format!("Prueba en escritorio · {remaining:.0} s");
            return (self.render(profile, test.center, null_mut(), label), true);
        }
        state.test = None;

        let profiles = &state.profile_list;
        if state.status.is_paused {
            return (self.hide("En pausa"), false);
        }
        if !profiles.iter().any(|profile| profile.is_enabled) {
            return (self.hide("Ningún perfil habilitado"), false);
        }
        let owner = foreground();
        if self.last_owner != owner {
            self.last_owner = owner;
            self.last_exe = executable_name(owner.1).unwrap_or_default();
        }
        let matching = profiles
            .iter()
            .find(|profile| profile.matches(&self.last_exe));
        if let Some(profile) = matching
            && let Some(center) = client_center(owner.0)
        {
            return (
                self.render(
                    profile,
                    center,
                    owner.0,
                    format!("En pantalla · {}", profile.name),
                ),
                false,
            );
        }
        (self.hide("Esperando juego activo"), false)
    }

    fn hide(&mut self, label: &str) -> String {
        self.overlay.hide();
        label.into()
    }

    fn render(
        &mut self,
        profile: &Profile,
        center: [i32; 2],
        target: HWND,
        label: String,
    ) -> String {
        match self.overlay.show(profile, center, target) {
            Ok(()) => {
                self.has_render_error = false;
                label
            }
            Err(error) => {
                if !self.has_render_error {
                    eprintln!("Superposición: {error}");
                    self.has_render_error = true;
                }
                self.hide("No se pudo dibujar la mira")
            }
        }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        unsafe {
            if self.has_tray {
                Shell_NotifyIconW(NIM_DELETE, &self.tray);
            }
            if self.has_hotkey {
                UnregisterHotKey(self.host, HOTKEY_ID);
            }
            KillTimer(self.host, TIMER_ID);
            DestroyWindow(self.host);
        }
    }
}

fn run(shared: Shared, ready: mpsc::SyncSender<io::Result<usize>>, actions: mpsc::Sender<Action>) {
    let mut native = match Native::create() {
        Ok(native) => native,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    native.tick(&shared, &actions);
    if ready.send(Ok(native.host as usize)).is_err() {
        return;
    }
    let mut msg = MSG::default();
    loop {
        if unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } <= 0 {
            break;
        }
        match (msg.hwnd == native.host, msg.message) {
            (true, WM_CLOSE) => break,
            (true, WM_TIMER | MSG_REFRESH) => native.tick(&shared, &actions),
            (true, WM_HOTKEY) => {
                toggle_pause(&shared);
                native.tick(&shared, &actions);
            }
            (true, MSG_TASKBAR) => {
                native.install_tray();
            }
            (true, MSG_TRAY) => tray_message(&native, &shared, &actions, msg.wParam),
            _ => unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
}

fn tray_message(native: &Native, shared: &Shared, actions: &mpsc::Sender<Action>, action: usize) {
    match action {
        MENU_OPEN => send_action(shared, actions, Action::Open),
        SHOW_MENU => match tray_menu(native.host) {
            MENU_OPEN => send_action(shared, actions, Action::Open),
            MENU_EXIT => send_action(shared, actions, Action::Exit),
            _ => {}
        },
        _ => {}
    }
}

fn send_action(shared: &Shared, actions: &mpsc::Sender<Action>, action: Action) {
    if actions.send(action).is_ok() {
        let state = shared.lock().unwrap();
        if state.panel != 0 && matches!(action, Action::Open) {
            // Mostrar en el hilo de la ventana y solicitar el foco desde la acción del usuario.
            unsafe {
                ShowWindowAsync(state.panel as HWND, SW_RESTORE);
                SetForegroundWindow(state.panel as HWND);
            }
        }
        repaint(&state);
    }
}
