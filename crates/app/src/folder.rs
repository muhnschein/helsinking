// SPDX-License-Identifier: GPL-3.0-or-later
use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

const FOLDER: &str = "io.github.muhnschein/helsinking";

pub fn file(name: &str) -> Option<PathBuf> {
    Some(data_home(env::var_os("XDG_DATA_HOME"), env::var_os("HOME"))?.join(FOLDER).join(name))
}

fn data_home(xdg: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let absolute = |value: OsString| Some(PathBuf::from(value)).filter(|path| path.is_absolute());
    xdg.and_then(absolute).or_else(|| Some(home.and_then(absolute)?.join(".local/share")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_folder_follows_xdg_and_ignores_relative_paths() {
        let os = |s: &str| Some(OsString::from(s));
        assert_eq!(data_home(os("/x"), os("/h")), Some("/x".into()));
        assert_eq!(data_home(os("x"), os("/h")), Some("/h/.local/share".into()));
        assert_eq!(data_home(None, None), None);
    }
}
