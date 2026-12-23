// SPDX-License-Identifier: GPL-3.0-or-later
use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const FOLDER: &str = "io.github.muhnschein/helsinking";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveFile(PathBuf);

impl SaveFile {
    pub fn named(name: &str) -> Option<Self> {
        Some(Self(data_home(env::var_os("XDG_DATA_HOME"), env::var_os("HOME"))?.join(FOLDER).join(name)))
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

fn data_home(xdg: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let absolute = |value: OsString| Some(PathBuf::from(value)).filter(|path| path.is_absolute());
    xdg.and_then(absolute).or_else(|| Some(home.and_then(absolute)?.join(".local/share")))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            Self(env::temp_dir().join(format!("helsinking-{}-{name}", std::process::id())))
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
    fn save_lands_in_the_folder_the_sandbox_opens() {
        let file = SaveFile::named("progress.json").unwrap();
        assert!(file.0.ends_with("io.github.muhnschein/helsinking/progress.json"));
    }

    #[test]
    fn data_folder_follows_xdg_and_ignores_relative_paths() {
        let os = |s: &str| Some(OsString::from(s));
        assert_eq!(data_home(os("/x"), os("/h")), Some("/x".into()));
        assert_eq!(data_home(os("x"), os("/h")), Some("/h/.local/share".into()));
        assert_eq!(data_home(None, None), None);
    }
}
