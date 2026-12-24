// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use helsinking_sim::progress::Progress;
use helsinking_view::Saved;

const NAME: &str = "progress.json";

pub fn plugin(app: &mut App) {
    if let Some(file) = SaveFile::named(NAME) {
        app.insert_resource(Saved(load(&file)))
            .insert_resource(file)
            .add_systems(Last, store.run_if(resource_exists_and_changed::<Saved>));
    }
}

fn load(file: &SaveFile) -> Progress {
    match file.read() {
        Ok(None) => Progress::default(),
        Ok(Some(text)) => serde_json::from_str(&text).unwrap_or_else(|error| {
            warn!("progress is unreadable and set aside: {error}");
            if let Err(error) = file.set_aside() {
                warn!("progress could not be set aside: {error}");
            }
            Progress::default()
        }),
        Err(error) => {
            warn!("progress could not be read: {error}");
            Progress::default()
        }
    }
}

fn store(saved: Res<Saved>, file: Res<SaveFile>) {
    if saved.is_added() {
        return;
    }
    let written =
        serde_json::to_string(&saved.0).map_err(io::Error::other).and_then(|text| file.write(&text));
    if let Err(error) = written {
        warn!("progress could not be saved: {error}");
    }
}

#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct SaveFile(PathBuf);

impl SaveFile {
    pub fn named(name: &str) -> Option<Self> {
        crate::folder::file(name).map(Self)
    }

    pub fn read(&self) -> io::Result<Option<String>> {
        match fs::read_to_string(&self.0) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub fn write(&self, text: &str) -> io::Result<()> {
        let folder = self.0.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(folder)?;
        let draft = self.0.with_extension("new");
        let mut file = File::create(&draft)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&draft, &self.0)
    }

    pub fn set_aside(&self) -> io::Result<()> {
        fs::rename(&self.0, self.0.with_extension("unreadable"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("helsinking-{}-{name}", std::process::id())))
        }

        fn file(&self) -> SaveFile {
            SaveFile(self.0.join("deep/progress.json"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn first_start_reads_nothing_then_last_write_wins() {
        let scratch = Scratch::new("write");
        let file = scratch.file();
        assert_eq!(file.read().unwrap(), None);
        file.write("one, and long").unwrap();
        file.write("two").unwrap();
        assert_eq!(file.read().unwrap().as_deref(), Some("two"));
        let left: Vec<_> = fs::read_dir(file.0.parent().unwrap()).unwrap().collect();
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn broken_file_is_kept_aside() {
        let scratch = Scratch::new("aside");
        let file = scratch.file();
        file.write("garbage").unwrap();
        file.set_aside().unwrap();
        assert_eq!(file.read().unwrap(), None);
        assert_eq!(fs::read_to_string(file.0.with_extension("unreadable")).unwrap(), "garbage");
    }

    #[test]
    fn progress_survives_a_restart_and_garbage_starts_over() {
        let scratch = Scratch::new("progress");
        let file = scratch.file();
        let mut progress = load(&file);
        assert_eq!(progress, Progress::default());
        progress.records.insert("here".into(), Default::default());
        let mut app = App::new();
        app.insert_resource(Saved(Progress::default()))
            .insert_resource(file.clone())
            .add_systems(Last, store.run_if(resource_exists_and_changed::<Saved>));
        app.update();
        assert_eq!(file.read().unwrap(), None);
        app.world_mut().resource_mut::<Saved>().0 = progress.clone();
        app.update();
        assert_eq!(load(&file), progress);
        file.write("garbage").unwrap();
        assert_eq!(load(&file), Progress::default());
        assert_eq!(file.read().unwrap(), None);
    }

    #[test]
    fn save_lands_in_the_folder_the_sandbox_opens() {
        let file = SaveFile::named("progress.json").unwrap();
        assert!(file.0.ends_with("io.github.muhnschein/helsinking/progress.json"));
    }
}
