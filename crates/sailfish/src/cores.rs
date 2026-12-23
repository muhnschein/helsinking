// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;
use std::io;
use std::mem;

const LEAST_CORES: usize = 2;

pub fn use_fast_cores() -> Result<Vec<usize>, String> {
    let speeds: Vec<(usize, u64)> =
        (0..libc::CPU_SETSIZE as usize).map_while(|core| Some((core, speed(core)?))).collect();
    let fast = fast_cores(&speeds);
    if !fast.is_empty() {
        stay_on(&fast).map_err(|e| format!("cannot choose processor cores: {e}"))?;
    }
    Ok(fast)
}

fn speed(core: usize) -> Option<u64> {
    ["cpu_capacity", "cpufreq/cpuinfo_max_freq"].iter().find_map(|name| {
        let text = fs::read_to_string(format!("/sys/devices/system/cpu/cpu{core}/{name}")).ok()?;
        text.trim().parse().ok()
    })
}

fn fast_cores(speeds: &[(usize, u64)]) -> Vec<usize> {
    let best = speeds.iter().map(|&(_, speed)| speed).max().unwrap_or(0);
    let fast: Vec<_> = speeds.iter().filter(|&&(_, s)| s * 3 > best * 2).map(|&(core, _)| core).collect();
    if fast.len() < LEAST_CORES || fast.len() == speeds.len() { Vec::new() } else { fast }
}

fn stay_on(cores: &[usize]) -> io::Result<()> {
    let result = unsafe {
        let mut set: libc::cpu_set_t = mem::zeroed();
        for &core in cores {
            libc::CPU_SET(core, &mut set);
        }
        libc::sched_setaffinity(0, mem::size_of::<libc::cpu_set_t>(), &raw const set)
    };
    if result == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choose(speeds: &[u64]) -> Vec<usize> {
        fast_cores(&speeds.iter().copied().enumerate().collect::<Vec<_>>())
    }

    #[test]
    fn small_cores_are_left_out() {
        assert_eq!(choose(&[400, 400, 400, 400, 1024, 1024, 1024, 1024]), [4, 5, 6, 7]);
        assert_eq!(choose(&[1024, 900, 900, 900, 300, 300]), [0, 1, 2, 3]);
    }

    #[test]
    fn every_core_stays_when_there_is_nothing_to_choose() {
        assert!(choose(&[1024; 4]).is_empty());
        assert!(choose(&[]).is_empty());
        assert!(choose(&[1024, 300, 300, 300]).is_empty());
    }

    #[test]
    fn thread_can_be_kept_on_the_cores_it_already_has() {
        std::thread::spawn(|| {
            let mut set: libc::cpu_set_t = unsafe { mem::zeroed() };
            let size = mem::size_of::<libc::cpu_set_t>();
            assert_eq!(unsafe { libc::sched_getaffinity(0, size, &raw mut set) }, 0);
            let mine: Vec<_> =
                (0..libc::CPU_SETSIZE as usize).filter(|&c| unsafe { libc::CPU_ISSET(c, &set) }).collect();
            stay_on(&mine[..1]).expect("own core");
            assert!(stay_on(&[]).is_err());
        })
        .join()
        .expect("thread");
    }
}
