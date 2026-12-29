//! When the screen began its last picture, as the system's compositor has it.

use std::time::Instant;

/// How long a picture of the screen stays, in seconds, and when one of them began.
#[cfg(windows)]
pub fn last() -> Option<(f64, Instant)> {
    use std::ffi::c_void;
    // DWM_TIMING_INFO of dwmapi.h, which packs it by one byte: the first fields are read, and room is kept for all of it
    const SIZE: u32 = 292;
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmGetCompositionTimingInfo(window: *mut c_void, info: *mut u8) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryPerformanceCounter(count: *mut i64) -> i32;
        fn QueryPerformanceFrequency(rate: *mut i64) -> i32;
    }
    let mut info = [0u8; SIZE as usize];
    info[..4].copy_from_slice(&SIZE.to_ne_bytes());
    let (mut count, mut rate) = (0i64, 0i64);
    // SAFETY: the buffer has the size it says, and the counters are written where they are.
    let ok = unsafe { DwmGetCompositionTimingInfo(std::ptr::null_mut(), info.as_mut_ptr()) == 0 && QueryPerformanceCounter(&mut count) != 0 && QueryPerformanceFrequency(&mut rate) != 0 };
    let now = Instant::now();
    if !ok || rate <= 0 {
        return None;
    }
    // cbSize, rateRefresh (two u32), qpcRefreshPeriod, rateCompose (two u32), qpcVBlank
    let long = |at: usize| u64::from_ne_bytes(info[at..at + 8].try_into().unwrap_or_default());
    let (every, begun) = (long(12) as f64 / rate as f64, count - long(28) as i64);
    if !(0.002..0.05).contains(&every) || begun < 0 || begun > rate {
        return None;
    }
    Some((every, now.checked_sub(std::time::Duration::from_secs_f64(begun as f64 / rate as f64))?))
}

#[cfg(not(windows))]
pub fn last() -> Option<(f64, Instant)> {
    None
}
