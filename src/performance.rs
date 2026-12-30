/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Telling the operating system what's important.
//!
//! Part of iPain, not of upstream touchHLE.

/// Which cores of a processor are fast, from the maximum frequency of each.
/// [None] if there's no point in choosing, or if there would be too few left.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn fast_cores(frequencies: &[u64]) -> Option<Vec<usize>> {
    let limit = frequencies.iter().max()? * 4 / 5;
    let cores: Vec<usize> = (0..frequencies.len())
        .filter(|&core| frequencies[core] >= limit)
        .collect();
    (cores.len() >= 3 && cores.len() < frequencies.len()).then_some(cores)
}

/// Phones and handhelds have slow cores for saving energy, and Android likes to
/// move threads there that have been waiting for a moment, which a game does
/// after every frame. All of an app's code runs on this thread, so it should
/// stay on the fast ones. Threads that get started later do that too.
#[cfg(target_os = "android")]
pub fn start_app() {
    let frequencies: Vec<u64> = (0..)
        .map_while(|core| {
            let path = format!("/sys/devices/system/cpu/cpu{core}/cpufreq/cpuinfo_max_freq");
            std::fs::read_to_string(path).ok()?.trim().parse().ok()
        })
        .collect();
    unsafe {
        // Like Android's THREAD_PRIORITY_URGENT_DISPLAY
        if libc::setpriority(libc::PRIO_PROCESS, 0, -8) != 0 {
            log!("Warning: Couldn't get a higher priority");
        }
        if let Some(cores) = fast_cores(&frequencies) {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            for &core in &cores {
                libc::CPU_SET(core, &mut set);
            }
            let res = libc::sched_setaffinity(0, size_of::<libc::cpu_set_t>(), &set);
            log!(
                "Fast cores: {:?} of {} ({})",
                cores,
                frequencies.len(),
                if res == 0 { "in use" } else { "not possible" }
            );
        }
    }
}
#[cfg(not(target_os = "android"))]
pub fn start_app() {}

#[cfg(test)]
mod tests {
    use super::fast_cores;

    #[test]
    fn cores() {
        // Snapdragon 8 Gen 2
        let frequencies = [2016, 2016, 2016, 2803, 2803, 2803, 2803, 3187];
        assert_eq!(fast_cores(&frequencies), Some(vec![3, 4, 5, 6, 7]));
        // Snapdragon 865
        let frequencies = [1804, 1804, 1804, 1804, 2419, 2419, 2419, 2841];
        assert_eq!(fast_cores(&frequencies), Some(vec![4, 5, 6, 7]));
        // All the same, only two fast ones, or unknown
        assert_eq!(fast_cores(&[2000; 4]), None);
        assert_eq!(fast_cores(&[1800, 1800, 1800, 1800, 2400, 2400]), None);
        assert_eq!(fast_cores(&[]), None);
    }
}
