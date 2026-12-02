//! Motion sensors on iOS — CoreMotion via objc2 (stubbed for now; reports zeros).

use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};

use rustudio_engine::device_sensors::Reading;

pub use rustudio_engine::device_sensors::Reading as SensorReading;

pub fn source() -> rustudio_engine::device_sensors::Source {
    rustudio_engine::device_sensors::Source {
        available: || {
            let a = available();
            (a.accelerometer, a.gyroscope)
        },
        set_enabled,
        latest,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Available {
    pub accelerometer: bool,
    pub gyroscope: bool,
}

static SHARED: Mutex<Reading> = Mutex::new(Reading {
    acceleration: [0.0; 3],
    gravity: [0.0; 3],
    gyro: [0.0; 3],
    rotation: [0.0, 0.0, 0.0, 1.0],
    acceleration_seq: 0,
    gravity_seq: 0,
    gyro_seq: 0,
    rotation_seq: 0,
});
static WANT_ACCEL: AtomicBool = AtomicBool::new(false);
static WANT_GYRO: AtomicBool = AtomicBool::new(false);
static AVAIL: OnceLock<Available> = OnceLock::new();

fn available() -> Available {
    *AVAIL.get_or_init(|| Available { accelerometer: false, gyroscope: false })
}

fn set_enabled(accel: bool, gyro: bool) {
    WANT_ACCEL.store(accel, Ordering::Relaxed);
    WANT_GYRO.store(gyro, Ordering::Relaxed);
    // TODO: Start CMMotionManager updates via objc2 when accel/gyro wanted.
    // For TrollStore build, sensors are stubbed; games still run.
}

fn latest() -> Reading {
    SHARED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
