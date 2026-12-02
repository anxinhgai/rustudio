//! Perf hints on iOS — no ADPF; stub.

use std::time::Duration;

pub fn wanted() -> bool { false }
pub fn frame(_actual: Duration, _target: Duration) {}
pub fn stop() {}
