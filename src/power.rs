//! Power policy + config types pushed from server → device.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerPolicy {
    /// Deep-sleep most of the time; wake on RTC timer to check for updates.
    ScheduledWake,
    /// Keep the WebSocket open with modem-sleep between heartbeats.
    AlwaysOn,
}

/// Server-pushed device configuration, applied atomically and acknowledged via `Receipt::Applied`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceConfig {
    pub power_policy: PowerPolicy,
    pub sleep_interval_sec: u32,
    pub heartbeat_interval_sec: u32,
}
