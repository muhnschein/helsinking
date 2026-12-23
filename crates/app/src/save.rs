// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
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
    fn save_lands_in_the_folder_the_sandbox_opens() {
        let file = SaveFile::named("progress.json").unwrap();
        assert!(file.0.ends_with("io.github.muhnschein/helsinking/progress.json"));
    }
}
