//! WebSocket message envelopes. `kind` discriminator chosen explicitly so future
//! variants can be added without breaking existing parsers.

use alloc::string::String;
use serde::{Deserialize, Serialize};

use crate::{DeviceConfig, DeviceId, EventId, ImageId, LogLevel, PowerPolicy, Sha256Hex, UnixSeconds, WakeReason};

/// Every server-originated event carries an `event_id` so the device can echo it
/// back in `Receipt`s — that's the bridge to the `device_events` audit table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ServerMsg {
    Hello {
        event_id: EventId,
        protocol_version: u16,
        server_time: UnixSeconds,
        heartbeat_interval_sec: u32,
    },
    Update {
        event_id: EventId,
        image_id: ImageId,
        blob_url: String,
        sha256: Sha256Hex,
        byte_len: u64,
        panel_model_id: i32,
    },
    Config {
        event_id: EventId,
        config: DeviceConfig,
    },
    Sleep {
        event_id: EventId,
        sleep_until: UnixSeconds,
    },
    Reboot {
        event_id: EventId,
    },
    /// Liveness keepalive. Not logged in `device_events`.
    Ping,
}

/// The point in the device's processing lifecycle a receipt represents. The same
/// `event_id` may be receipted twice (Received → Applied) for events whose effect
/// takes observable time on the device (Update, Config, Reboot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptPhase {
    /// Bytes / directive received and understood.
    Received,
    /// Effect fully applied (panel refreshed, config persisted, reboot scheduled).
    Applied,
    /// Terminal failure.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeviceMsg {
    Hello {
        device_id: DeviceId,
        fw_version: String,
        panel_model_id: i32,
        battery_mv: Option<u16>,
        rssi_dbm: Option<i16>,
        wake_reason: WakeReason,
        /// Last event the device knows it has *applied*; lets the server replay
        /// anything newer that's still pending. `None` on first-ever boot.
        last_event_id: Option<EventId>,
    },
    Receipt {
        event_id: EventId,
        phase: ReceiptPhase,
        error: Option<String>,
        battery_mv: Option<u16>,
        rssi_dbm: Option<i16>,
    },
    Heartbeat {
        battery_mv: Option<u16>,
        rssi_dbm: Option<i16>,
        awake_ms: u32,
        last_event_id: Option<EventId>,
        free_heap_b: Option<u32>,
    },
    Log {
        level: LogLevel,
        msg: String,
        event_id: Option<EventId>,
    },
    Pong,
}

/// Server-originated event kinds — mirrors the discriminator on `device_events.kind`.
/// Lives in `proto` because the dashboard surfaces these names verbatim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    UpdateImage,
    ConfigChange,
    SleepDirective,
    RebootRequest,
    ClaimCompleted,
    OtaOffered,
}

impl EventKind {
    /// True if this event kind has an observable post-receipt effect (i.e. expects an `Applied`
    /// receipt to follow `Received`). False if `Received` is terminal.
    pub fn expects_applied(self) -> bool {
        matches!(self, EventKind::UpdateImage | EventKind::ConfigChange | EventKind::RebootRequest | EventKind::OtaOffered)
    }
}

impl ServerMsg {
    /// Map a `ServerMsg` to the `EventKind` it represents, for logging. Returns
    /// `None` for non-event traffic (Ping).
    pub fn event_kind(&self) -> Option<EventKind> {
        Some(match self {
            ServerMsg::Hello { .. } => return None,
            ServerMsg::Update { .. } => EventKind::UpdateImage,
            ServerMsg::Config { .. } => EventKind::ConfigChange,
            ServerMsg::Sleep { .. } => EventKind::SleepDirective,
            ServerMsg::Reboot { .. } => EventKind::RebootRequest,
            ServerMsg::Ping => return None,
        })
    }

    pub fn event_id(&self) -> Option<EventId> {
        Some(match self {
            ServerMsg::Hello { event_id, .. }
            | ServerMsg::Update { event_id, .. }
            | ServerMsg::Config { event_id, .. }
            | ServerMsg::Sleep { event_id, .. }
            | ServerMsg::Reboot { event_id } => *event_id,
            ServerMsg::Ping => return None,
        })
    }
}

/// Default power configuration — pushed to brand-new devices on first Hello.
impl DeviceConfig {
    pub const DEFAULT_SCHEDULED: Self = Self {
        power_policy: PowerPolicy::ScheduledWake,
        sleep_interval_sec: 21_600, // 6 hours — matches reTerminal E-series spec
        heartbeat_interval_sec: 60,
    };
    pub const DEFAULT_ALWAYS_ON: Self = Self {
        power_policy: PowerPolicy::AlwaysOn,
        sleep_interval_sec: 60,
        heartbeat_interval_sec: 30,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColorMode, PackingKind};

    #[test]
    fn server_update_roundtrip() {
        let msg = ServerMsg::Update {
            event_id: EventId::new(),
            image_id: ImageId::new(),
            blob_url: "https://blob/abc".into(),
            sha256: Sha256Hex("deadbeef".into()),
            byte_len: 48_000,
            panel_model_id: 1,
        };
        let json = serde_json::to_string(&msg).unwrap();
        let back: ServerMsg = serde_json::from_str(&json).unwrap();
        assert_eq!(msg, back);
    }

    #[test]
    fn device_receipt_roundtrip() {
        let msg = DeviceMsg::Receipt {
            event_id: EventId::new(),
            phase: ReceiptPhase::Applied,
            error: None,
            battery_mv: Some(3850),
            rssi_dbm: Some(-62),
        };
        let json = serde_json::to_string(&msg).unwrap();
        let back: DeviceMsg = serde_json::from_str(&json).unwrap();
        assert_eq!(msg, back);
    }

    #[test]
    fn color_mode_serializes_snake_case() {
        assert_eq!(serde_json::to_string(&ColorMode::Mono1bpp).unwrap(), "\"mono1bpp\"");
        assert_eq!(serde_json::to_string(&ColorMode::Gray16).unwrap(), "\"gray16\"");
        assert_eq!(serde_json::to_string(&PackingKind::AcepIndexed4bpp).unwrap(), "\"acep_indexed4bpp\"");
    }

    #[test]
    fn event_kind_applied_classification() {
        assert!(EventKind::UpdateImage.expects_applied());
        assert!(!EventKind::SleepDirective.expects_applied());
    }

    #[test]
    fn server_msg_event_id_extraction() {
        let eid = EventId::new();
        let msg = ServerMsg::Sleep { event_id: eid, sleep_until: UnixSeconds(0) };
        assert_eq!(msg.event_id(), Some(eid));
        assert_eq!(ServerMsg::Ping.event_id(), None);
    }
}
