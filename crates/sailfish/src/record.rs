// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs::{self, File};
use std::io::{self, IsTerminal};
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileTypeExt;
use std::path::Path;

pub fn keep_record(path: &Path) {
    if !is_watched()
        && let Err(error) = redirect(path)
    {
        eprintln!("no record in {}: {error}", path.display());
    }
}

fn is_watched() -> bool {
    let kept = fs::metadata("/proc/self/fd/2").is_ok_and(|to| to.file_type().is_fifo() || to.is_file());
    kept || io::stderr().is_terminal() || std::env::var_os("HARNESS_FRAMELOG").is_some()
}

fn redirect(path: &Path) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let file = File::create(path)?;
    for output in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        if unsafe { libc::dup2(file.as_raw_fd(), output) } < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
