//! iOS memory reporting — resident size via Mach, device info via host_info.

use std::sync::Mutex;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(1);
// Catch growth while a large place is loading, not only after another
// quarter-gigabyte has been retained (which may be after iOS jetsam).
const STEP_UP_MB: u64 = 64;
const STEP_DOWN_MB: u64 = 256;

struct Watch {
    read: Instant,
    logged: Option<(u64, Instant)>,
}
static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

pub fn resident_mb() -> Option<u64> {
    unsafe {
        let mut info: libc::mach_task_basic_info = std::mem::zeroed();
        let mut count = (std::mem::size_of::<libc::mach_task_basic_info>() / std::mem::size_of::<libc::natural_t>()) as libc::mach_msg_type_number_t;
        #[allow(deprecated)]
        let task = libc::mach_task_self();
        let r = libc::task_info(task, libc::MACH_TASK_BASIC_INFO, (&raw mut info).cast(), &mut count);
        if r == libc::KERN_SUCCESS {
            Some(info.resident_size / (1024 * 1024))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DeviceMemory {
    pub total_mb: u64,
    pub available_mb: u64,
    pub threshold_mb: u64,
    pub low: bool,
}

pub fn device_memory() -> Option<DeviceMemory> {
    unsafe extern "C" {
        fn os_proc_available_memory() -> usize;
    }
    let mut total = 0u64;
    let mut len = std::mem::size_of::<u64>();
    // SAFETY: sysctlbyname writes exactly `len` bytes to `total`; the name
    // is static and the availability call is present from iOS 13, our
    // deployment target.
    let ok = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut total).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        ) == 0
    };
    if !ok || total == 0 {
        return None;
    }
    let available = unsafe { os_proc_available_memory() } as u64;
    let threshold = (total / 10).clamp(256 * 1024 * 1024, 768 * 1024 * 1024);
    Some(DeviceMemory {
        total_mb: total >> 20,
        available_mb: available >> 20,
        threshold_mb: threshold >> 20,
        low: available > 0 && available < threshold,
    })
}

fn device_line() -> String {
    match device_memory() {
        Some(d) => format!("; device: {} MB, {} MB available", d.total_mb, d.available_mb),
        None => String::new(),
    }
}

pub fn tick(doing: &str, detail: impl FnOnce() -> String) {
    let now = Instant::now();
    // Take this once: the old two checks consumed the notification before
    // the cleanup branch, so UIKit's warning was logged but never trimmed.
    let low = crate::android::lifecycle::take_low_memory();
    if low {
        rustudio_core::heap::trim();
        log::warn!("memory: low-memory warning (resident {} MB){}", resident_mb().unwrap_or(0), device_line());
    }
    let mut watch = WATCH.lock().unwrap_or_else(|e| e.into_inner());
    let w = watch.get_or_insert(Watch { read: now - EVERY, logged: None });
    if now.duration_since(w.read) < EVERY {
        return;
    }
    w.read = now;
    let Some(mb) = resident_mb() else { return };
    let (prev_mb, prev_when) = w.logged.unwrap_or((mb, now));
    let up = mb >= prev_mb + STEP_UP_MB;
    let down = mb + STEP_DOWN_MB <= prev_mb;
    let first = w.logged.is_none();
    if !(first || up || down || low) {
        return;
    }
    let delta = mb as i64 - prev_mb as i64;
    let elapsed = now.duration_since(prev_when).as_secs_f32();
    let det = detail();
    if first {
        log::info!("memory: {mb} MB resident{} — {doing}{}", device_line(), if det.is_empty() { String::new() } else { format!(" — {det}") });
    } else {
        log::info!("memory: {mb} MB resident ({}{} MB in {elapsed:.1}s){} — {doing}{}", if delta >= 0 { "+" } else { "" }, delta, device_line(), if det.is_empty() { String::new() } else { format!(" — {det}") });
    }
    w.logged = Some((mb, now));
}

pub fn gpu_line(_device: &egui_wgpu::wgpu::Device) -> String {
    String::new()
}
