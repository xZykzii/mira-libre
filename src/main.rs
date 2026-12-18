#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
mod editor;
mod editor_controls;
mod model;
mod render;
mod valorant;
mod win32;

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use eframe::egui;
use uuid::Uuid;

use crate::editor::Editor;
use crate::model::Profiles;
use crate::win32::{BACKGROUND_ARGUMENT, Instance, launch_message};

const MAX_FILE_SIZE: u64 = 1024 * 1024;
const EDITOR_SIZE: [f32; 2] = [1096.0, 750.0];
const EDITOR_MINIMUM: [f32; 2] = [848.0, 605.0];

fn main() {
    let is_background = std::env::args_os().skip(1).any(|arg| {
        arg.to_string_lossy()
            .eq_ignore_ascii_case(BACKGROUND_ARGUMENT)
    });
    let _instance = match Instance::acquire() {
        Ok(Some(instance)) => instance,
        Ok(None) => {
            if !is_background {
                launch_message(
                    "Mira Libre ya está abierta. Puedes abrirla desde el icono junto al reloj.",
                );
            }
            return;
        }
        Err(error) => {
            eprintln!("{error}");
            launch_message("No se pudo iniciar Mira Libre.");
            return;
        }
    };

    let store = match ProfileStore::local() {
        Ok(store) => store,
        Err(error) => {
            eprintln!("{error}");
            launch_message("No se pudo determinar dónde guardar los perfiles.");
            return;
        }
    };
    let (profiles, load_feedback) = store.load();
    let desktop = match desktop::Desktop::start(profiles.games.clone()) {
        Ok(desktop) => desktop,
        Err(error) => {
            eprintln!("{error}");
            launch_message("No se pudo iniciar la superposición de Mira Libre.");
            return;
        }
    };
    if is_background && !desktop.wait_to_open() {
        return;
    }

    let viewport = egui::ViewportBuilder::default()
        .with_inner_size(EDITOR_SIZE)
        .with_min_inner_size(EDITOR_MINIMUM)
        .with_icon(editor_icon());
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native(
        "Mira Libre",
        options,
        Box::new(move |creation| {
            Ok(Box::new(Editor::new(
                creation,
                store,
                profiles,
                desktop,
                load_feedback,
            )?))
        }),
    );
    if let Err(error) = result {
        eprintln!("{error}");
        launch_message("No se pudo abrir el editor de Mira Libre.");
    }
}

fn editor_icon() -> egui::IconData {
    match image::load_from_memory_with_format(
        include_bytes!("../MiraLibre.ico"),
        image::ImageFormat::Ico,
    ) {
        Ok(image) => {
            let rgba = image.into_rgba8();
            let (width, height) = rgba.dimensions();
            egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            }
        }
        Err(error) => {
            eprintln!("Icono: {error}");
            egui::IconData::default()
        }
    }
}

struct ProfileStore(PathBuf);

impl ProfileStore {
    fn local() -> io::Result<Self> {
        let local = std::env::var_os("LOCALAPPDATA")
            .filter(|value| !value.is_empty())
            .ok_or_else(|| io::Error::other("falta LOCALAPPDATA"))?;
        Ok(Self(
            PathBuf::from(local).join("MiraLibre").join("perfiles.json"),
        ))
    }

    fn load(&self) -> (Profiles, &'static str) {
        let file = match File::open(&self.0) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return (Profiles::initial(), "");
            }
            Err(error) => {
                eprintln!("Perfiles: {error}");
                return (
                    Profiles::initial(),
                    "No se pudo leer el archivo de perfiles.",
                );
            }
        };
        match Self::decode(file) {
            Ok(profiles) => (profiles, ""),
            Err(error) => {
                eprintln!("Perfiles: {error}");
                let backup = self
                    .0
                    .with_extension(format!("json.{}.bak", Uuid::new_v4().simple()));
                let status = match fs::copy(&self.0, backup) {
                    Ok(_) => {
                        "Se recuperaron los perfiles iniciales y se respaldó el archivo anterior."
                    }
                    Err(error) => {
                        eprintln!("Respaldo de perfiles: {error}");
                        "Se recuperaron los perfiles iniciales. El respaldo falló."
                    }
                };
                (Profiles::initial(), status)
            }
        }
    }

    fn decode(reader: impl Read) -> io::Result<Profiles> {
        let mut bytes = Vec::new();
        reader.take(MAX_FILE_SIZE + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_FILE_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "archivo demasiado grande",
            ));
        }
        let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let mut profiles: Profiles = serde_json::from_slice(json)?;
        profiles.normalize();
        Ok(profiles)
    }

    fn save(&self, profiles: &Profiles) -> io::Result<()> {
        let folder = self.0.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(folder)?;
        let mut temp = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer_pretty(&mut temp, profiles)?;
        temp.write_all(b"\n")?;
        temp.as_file().sync_all()?;
        temp.persist(&self.0)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carga_y_guarda_el_formato_pascalcase_de_wpf() {
        let json = br##"{
            "SelectedId":"382cd2b1-fc1f-424b-883b-e5274bd80a05",
            "Games":[{
                "Id":"382cd2b1-fc1f-424b-883b-e5274bd80a05",
                "Name":"ROB RUN", "Executable":"ROB RUN.exe", "IsEnabled":true,
                "Shape":{"Hex":"#FaBA77","HasDot":true,"Color":{"R":250},"Outer":null},
                "Scale":1.5, "OffsetX":-25, "Opacity":0.6
            },null,{
                "Id":"382cd2b1-fc1f-424b-883b-e5274bd80a05",
                "Name":"Duplicado","Executable":"rob run.EXE","IsEnabled":true
            }]
        }"##;
        let profiles = ProfileStore::decode(&json[..]).unwrap();
        let first = &profiles.games[profiles.selected_index().unwrap()];
        assert!(first.matches("rob run.EXE"));
        assert!(first.shape.has_dot);
        assert_eq!(first.shape.hex, "FABA77");
        assert_eq!(first.shape.outer.gap, 10);
        assert_eq!(
            (first.scale, first.opacity, first.offset_x),
            (1.5, 0.6, -25)
        );
        assert!(!profiles.games[1].is_enabled);
        assert_ne!(profiles.games[0].id, profiles.games[1].id);

        let temp = tempfile::tempdir().unwrap();
        let store = ProfileStore(temp.path().join("MiraLibre/perfiles.json"));
        store.save(&profiles).unwrap();
        let mut edited = profiles.clone();
        edited.games[0].offset_x = 32;
        store.save(&edited).unwrap();
        assert_eq!(store.load().0, edited);
        let written = fs::read_to_string(&store.0).unwrap();
        assert!(written.contains("\"IsEnabled\": true"));
    }

    #[test]
    fn conserva_un_archivo_danado_y_rechaza_uno_demasiado_grande() {
        let temp = tempfile::tempdir().unwrap();
        let store = ProfileStore(temp.path().join("perfiles.json"));
        fs::write(&store.0, b"archivo original").unwrap();
        let (profiles, message) = store.load();
        assert_eq!(profiles.games.len(), 3);
        assert!(message.contains("respaldó"));
        assert_eq!(fs::read(&store.0).unwrap(), b"archivo original");
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
        assert!(ProfileStore::decode(io::repeat(b' ')).is_err());
    }

    #[test]
    fn un_archivo_sin_perfiles_se_puede_volver_a_abrir() {
        let profiles = ProfileStore::decode(b"{\"Games\":[]}".as_slice()).unwrap();
        assert!(profiles.games.is_empty());
        assert_eq!(profiles.selected_index(), None);
    }
}
