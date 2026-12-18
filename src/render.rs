use std::io;
use std::mem::size_of;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

use crate::win32::window;

const OVERLAY_CLASS: &str = "MiraLibreRustOverlay";

use crate::model::{Lines, MAX_OUTLINE_THICKNESS, MAX_SCALE, OUTER_LIMITS, Profile, Shape};

const OVERLAY_MARGIN: i32 = 8;
pub const OVERLAY_SIZE: i32 = OVERLAY_MARGIN
    + 2 * MAX_SCALE as i32 * (OUTER_LIMITS.gap + OUTER_LIMITS.length + MAX_OUTLINE_THICKNESS);
pub const PREVIEW_WIDTH: usize = 448;
pub const PREVIEW_HEIGHT: usize = 226;
const PREVIEW_ZOOM: f64 = 5.0;
const PREVIEW_MARGIN: f64 = 0.44;
const BYTE_MAX: f64 = u8::MAX as f64;
const Z_ORDER_CHECK_INTERVAL: Duration = Duration::from_secs(1);
const Z_ORDER_WINDOW_LIMIT: usize = 1024;

#[derive(Clone, Copy)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Area {
    fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    fn inflate(self, amount: f64) -> Self {
        Self::new(
            self.left - amount,
            self.top - amount,
            self.right + amount,
            self.bottom + amount,
        )
    }

    fn place(self, size: [usize; 2], zoom: f64) -> Self {
        let cx = size[0] as f64 / 2.0;
        let cy = size[1] as f64 / 2.0;
        Self::new(
            cx + self.left * zoom,
            cy + self.top * zoom,
            cx + self.right * zoom,
            cy + self.bottom * zoom,
        )
    }

    fn reach(self) -> f64 {
        self.left
            .abs()
            .max(self.top.abs())
            .max(self.right.abs())
            .max(self.bottom.abs())
    }

    fn for_pixels(self, [width, height]: [usize; 2], mut apply: impl FnMut(usize, f64)) {
        let xmin = self.left.floor().max(0.0) as usize;
        let ymin = self.top.floor().max(0.0) as usize;
        let xmax = (self.right.ceil() as usize).min(width);
        let ymax = (self.bottom.ceil() as usize).min(height);
        for y in ymin..ymax {
            let fy = y as f64;
            let vertical = self.bottom.min(fy + 1.0) - self.top.max(fy);
            for x in xmin..xmax {
                let fx = x as f64;
                let horizontal = self.right.min(fx + 1.0) - self.left.max(fx);
                apply(y * width + x, vertical * horizontal);
            }
        }
    }
}

struct Mark {
    area: Area,
    opacity: f64,
}

fn marks(shape: &Shape) -> Vec<Mark> {
    let mut marks = Vec::new();
    add_lines(&mut marks, shape.outer);
    add_lines(&mut marks, shape.inner);
    if shape.has_dot && shape.dot_opacity > 0.0 {
        let half = f64::from(shape.dot_thickness) / 2.0;
        marks.push(Mark {
            area: Area::new(-half, -half, half, half),
            opacity: shape.dot_opacity,
        });
    }
    marks
}

fn add_lines(marks: &mut Vec<Mark>, lines: Lines) {
    if !lines.is_visible || lines.thickness == 0 || lines.opacity == 0.0 {
        return;
    }
    let half = f64::from(lines.thickness) / 2.0;
    let gap = f64::from(lines.gap);
    let horizontal = f64::from(lines.length);
    let vertical = f64::from(lines.vertical_length());
    let mut add = |area| {
        marks.push(Mark {
            area,
            opacity: lines.opacity,
        })
    };
    if horizontal > 0.0 {
        add(Area::new(-gap - horizontal, -half, -gap, half));
        add(Area::new(gap, -half, gap + horizontal, half));
    }
    if vertical > 0.0 {
        add(Area::new(-half, -gap - vertical, half, -gap));
        add(Area::new(-half, gap, half, gap + vertical));
    }
}

#[derive(Clone, Copy, Default)]
struct Pixel {
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
}

impl Pixel {
    fn blend(&mut self, [red, green, blue]: [u8; 3], alpha: f64) {
        let fade = 1.0 - alpha;
        self.red = f64::from(red) * alpha + self.red * fade;
        self.green = f64::from(green) * alpha + self.green * fade;
        self.blue = f64::from(blue) * alpha + self.blue * fade;
        self.alpha = alpha + self.alpha * fade;
    }

    fn rgba(self, opacity: f64) -> [u8; 4] {
        [self.red, self.green, self.blue, self.alpha * BYTE_MAX]
            .map(|value| (value * opacity).round() as u8)
    }
}

fn paint(profile: &Profile, marks: &[Mark], zoom: f64, size: [usize; 2]) -> Vec<Pixel> {
    let mut pixels = vec![Pixel::default(); size[0] * size[1]];
    let shape = &profile.shape;
    if profile.opacity <= 0.0 {
        return pixels;
    }
    if shape.has_outline && shape.outline_opacity > 0.0 {
        for mark in marks {
            let area = mark.area.inflate(f64::from(shape.outline_thickness));
            area.place(size, zoom).for_pixels(size, |index, coverage| {
                // El contorno comparte una sola capa donde se superponen varias marcas.
                let alpha = coverage * shape.outline_opacity;
                pixels[index].alpha = pixels[index].alpha.max(alpha);
            });
        }
    }
    let rgb = shape.rgb();
    for mark in marks {
        mark.area
            .place(size, zoom)
            .for_pixels(size, |index, coverage| {
                pixels[index].blend(rgb, coverage * mark.opacity);
            });
    }
    pixels
}

pub fn overlay_pixels(profile: &Profile, buffer: &mut [u32]) {
    let marks = marks(&profile.shape);
    let size = [OVERLAY_SIZE as usize; 2];
    let pixels = paint(profile, &marks, profile.scale, size);
    for (destination, color) in buffer.iter_mut().zip(pixels) {
        let [red, green, blue, alpha] = color.rgba(profile.opacity);
        *destination = u32::from_le_bytes([blue, green, red, alpha]);
    }
}

pub fn preview(profile: &Profile) -> eframe::egui::ColorImage {
    let size = [PREVIEW_WIDTH, PREVIEW_HEIGHT];
    let marks = marks(&profile.shape);
    let outline = if profile.shape.has_outline {
        f64::from(profile.shape.outline_thickness)
    } else {
        0.0
    };
    let reach = marks
        .iter()
        .map(|mark| mark.area.reach())
        .fold(0.0, f64::max)
        + outline;
    let max_zoom = PREVIEW_HEIGHT as f64 * PREVIEW_MARGIN / reach.max(1.0);
    let zoom = (PREVIEW_ZOOM * profile.scale).min(max_zoom);
    let pixels = paint(profile, &marks, zoom, size);
    let colors = pixels
        .into_iter()
        .map(|color| {
            let [red, green, blue, alpha] = color.rgba(profile.opacity);
            eframe::egui::Color32::from_rgba_premultiplied(red, green, blue, alpha)
        })
        .collect();
    eframe::egui::ColorImage::new(size, colors)
}

pub struct Overlay {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u32,
    center: Option<[i32; 2]>,
    last_visual: Option<Profile>,
    next_order_check: Instant,
    last_target: HWND,
}

impl Overlay {
    pub fn new() -> io::Result<Self> {
        let styles =
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let hwnd = window(
            OVERLAY_CLASS,
            "Mira Libre · Superposición",
            styles,
            Some(DefWindowProcW),
        )?;
        let mut overlay = Self {
            hwnd,
            dc: null_mut(),
            bitmap: null_mut(),
            original: null_mut(),
            bits: null_mut(),
            center: None,
            last_visual: None,
            next_order_check: Instant::now(),
            last_target: null_mut(),
        };
        overlay.allocate()?;
        Ok(overlay)
    }

    fn allocate(&mut self) -> io::Result<()> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: OVERLAY_SIZE,
                biHeight: -OVERLAY_SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // El DIB vive hasta Drop y solo lo usa este hilo.
        unsafe {
            self.dc = CreateCompatibleDC(null_mut());
            if self.dc.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut bits = null_mut();
            self.bitmap =
                CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if self.bitmap.is_null() || bits.is_null() {
                return Err(io::Error::last_os_error());
            }
            self.bits = bits.cast();
            self.original = SelectObject(self.dc, self.bitmap);
            if self.original.is_null() {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn show(&mut self, profile: &Profile, [x, y]: [i32; 2], target: HWND) -> io::Result<()> {
        let center = [x + profile.offset_x, y + profile.offset_y];
        let has_new_shape = self.last_visual.as_ref().is_none_or(|last| {
            last.shape != profile.shape
                || last.scale != profile.scale
                || last.opacity != profile.opacity
        });
        if has_new_shape {
            let length = (OVERLAY_SIZE * OVERLAY_SIZE) as usize;
            let bits = unsafe { std::slice::from_raw_parts_mut(self.bits, length) };
            overlay_pixels(profile, bits);
            self.last_visual = Some(profile.clone());
        }
        if has_new_shape || self.center != Some(center) {
            self.upload(center)?;
        }
        self.keep_above(target)?;
        self.center = Some(center);
        Ok(())
    }

    fn keep_above(&mut self, target: HWND) -> io::Result<()> {
        let now = Instant::now();
        let is_hidden = self.center.is_none();
        if !is_hidden
            && (target.is_null() || (target == self.last_target && now < self.next_order_check))
        {
            return Ok(());
        }
        self.last_target = target;
        self.next_order_check = now + Z_ORDER_CHECK_INTERVAL;
        if !is_hidden && !self.is_behind(target) {
            return Ok(());
        }
        // Reordenar solo la mira cuando haga falta, conservando el foco del juego.
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW;
        if unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn is_behind(&self, target: HWND) -> bool {
        let mut window = self.hwnd;
        // Limitar el recorrido porque otras apps pueden reordenar sus ventanas al mismo tiempo.
        for _ in 0..Z_ORDER_WINDOW_LIMIT {
            window = unsafe { GetWindow(window, GW_HWNDPREV) };
            if window.is_null() {
                break;
            }
            if window == target {
                return true;
            }
        }
        false
    }

    fn upload(&self, center: [i32; 2]) -> io::Result<()> {
        let [cx, cy] = center;
        let position = POINT {
            x: cx - OVERLAY_SIZE / 2,
            y: cy - OVERLAY_SIZE / 2,
        };
        let size = SIZE {
            cx: OVERLAY_SIZE,
            cy: OVERLAY_SIZE,
        };
        let source = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
            SourceConstantAlpha: u8::MAX,
            ..Default::default()
        };
        // UpdateLayeredWindow consume píxeles BGRA con alfa premultiplicado.
        unsafe {
            if UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &position,
                &size,
                self.dc,
                &source,
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        if self.center.take().is_some() {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            if !self.original.is_null() {
                SelectObject(self.dc, self.original);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
            DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null;
    use std::thread;
    use windows_sys::Win32::System::StationsAndDesktops::*;

    fn test_target() -> HWND {
        let target = window(
            "MiraLibreTestTarget",
            "Ventana de prueba",
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            Some(DefWindowProcW),
        )
        .unwrap();
        assert_ne!(
            unsafe {
                SetWindowPos(
                    target,
                    HWND_TOPMOST,
                    0,
                    0,
                    320,
                    240,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
            },
            0
        );
        target
    }

    #[test]
    fn recupera_el_orden_de_la_mira_al_reabrir_la_ventana() {
        let name = format!("MiraLibreTest-{}\0", uuid::Uuid::new_v4());
        let name: Vec<u16> = name.encode_utf16().collect();
        let access = DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS;
        // El escritorio de prueba permanece fuera de la sesión de pantalla del usuario.
        let desktop = unsafe { CreateDesktopW(name.as_ptr(), null(), null(), 0, access, null()) };
        assert!(!desktop.is_null(), "{}", io::Error::last_os_error());
        let handle = desktop as usize;
        let result = thread::spawn(move || {
            assert_ne!(unsafe { SetThreadDesktop(handle as HDESK) }, 0);
            let mut overlay = Overlay::new().unwrap();
            let profile = Profile::default();
            let center = [160, 120];
            let target = test_target();
            overlay.show(&profile, center, target).unwrap();
            assert_ne!(unsafe { IsWindowVisible(overlay.hwnd) }, 0);
            assert_eq!(unsafe { GetWindow(target, GW_HWNDPREV) }, overlay.hwnd);

            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            assert_ne!(
                unsafe { SetWindowPos(target, HWND_TOPMOST, 0, 0, 0, 0, flags) },
                0
            );
            assert!(overlay.is_behind(target));
            overlay.next_order_check = Instant::now();
            overlay.show(&profile, center, target).unwrap();
            assert_eq!(unsafe { GetWindow(target, GW_HWNDPREV) }, overlay.hwnd);

            overlay.hide();
            assert_eq!(unsafe { IsWindowVisible(overlay.hwnd) }, 0);
            unsafe { DestroyWindow(target) };
            let reopened = test_target();
            overlay.show(&profile, center, reopened).unwrap();
            assert_eq!(unsafe { GetWindow(reopened, GW_HWNDPREV) }, overlay.hwnd);
            unsafe { DestroyWindow(reopened) };
        })
        .join();
        assert_ne!(unsafe { CloseDesktop(desktop) }, 0);
        result.unwrap();
    }

    #[test]
    fn centro_y_canal_alfa_respetan_opacidad_y_color() {
        let shape = Shape {
            has_outline: false,
            dot_thickness: 2,
            ..Shape::dot()
        };
        let profile = Profile {
            shape,
            opacity: 0.5,
            ..Profile::default()
        };
        let size = OVERLAY_SIZE as usize;
        let mut buffer = vec![0; size * size];
        overlay_pixels(&profile, &mut buffer);
        assert_eq!(buffer[0], 0);
        let center = size * (size / 2) + size / 2;
        assert_eq!(buffer[center].to_le_bytes(), [50, 128, 107, 128]);
        assert_eq!(buffer.iter().filter(|&&value| value != 0).count(), 4);
    }

    #[test]
    fn un_trazo_horizontal_puede_existir_sin_el_vertical() {
        let mut profile = Profile::default();
        profile.shape.inner.is_independent = true;
        profile.shape.inner.vertical_length = 0;
        let buffer = paint(&profile, &marks(&profile.shape), 1.0, [32, 32]);
        assert_eq!(buffer.iter().filter(|pixel| pixel.alpha > 0.0).count(), 16);
    }
}
