//! REST polling-protocol types — the wire shapes used by
//! `POST /api/device/register`, `GET /api/device/state`, and
//! `POST /api/device/ack`.
//!
//! The original protocol was WebSocket-shaped (see `messages.rs`).
//! The polling variant landed later as a simpler "wake → fetch →
//! sleep" model for battery-powered devices. These types were
//! initially duplicated in the firmware and backend independently;
//! consolidated here so both sides see the same wire schema and
//! can break together on field changes.
//!
//! All structs are `#[serde(default)]` on optional fields so a
//! response that omits a field doesn't fail to deserialise — the
//! firmware tolerates older backends (and vice versa) by treating
//! missing fields as `None`.

use alloc::string::String;
use serde::{Deserialize, Serialize};

use crate::DeviceConfig;

// ── Identity sent to /register ──

/// Hardware identity the firmware POSTs to `/api/device/register` on
/// first boot. Backend looks the device up by MAC and either mints a
/// new device row + claim code, or returns the existing one
/// (idempotent on MAC).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceIdentity {
    /// Canonical lowercase form (`aa:bb:cc:dd:ee:ff`).
    pub mac: String,
    pub panel_model_id: i32,
    pub fw_version: String,
}

/// Response to `POST /api/device/register`. Carries everything the
/// device needs to enter the adoption view.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceRegistration {
    /// Backend-assigned UUID. Stable across re-registers.
    pub device_uuid: String,
    /// Opaque bearer token the firmware uses on all subsequent
    /// device-authenticated calls.
    pub device_token: String,
    /// Short claim code the user enters in the dashboard adoption
    /// flow.
    pub claim_code: String,
}

// ── Response to /state ──

/// Polling-protocol /state response. The firmware GETs this each
/// wake to learn what to render + when to wake again.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceState {
    /// Pending image to render, if any. `None` means "nothing new,
    /// keep the previous frame and sleep until next_check_at".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageRef>,
    /// Power configuration the firmware should honour on production
    /// devices. Dev builds may override (see project_dev_build_always_on
    /// memory).
    pub config: DeviceConfig,
    /// Unix seconds — the latest the device should wake by.
    pub next_check_at: u64,
    /// Firmware update offer. `None` most polls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware_update: Option<FirmwareUpdate>,
    /// User-supplied friendly name. Pre-adoption: backend's
    /// auto-generated `device-XXXX`. Post-adoption: whatever the
    /// user set in the dashboard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Echo of the device's backend-assigned UUID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_uuid: Option<String>,
    /// Email of the user whose project this device sits in. `None`
    /// while the device is still in the unclaimed pool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_email: Option<String>,
    /// Friendly name of the project. `None` for unclaimed devices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    /// Cardstock playlist for the device's "ready" view. Carried as
    /// a raw JSON string so that `paperanywhere-proto` stays
    /// decoupled from the `cardstock` crate — consumers deserialise
    /// this into their own `cardstock::Playlist` at the seam.
    /// Functional isolation: proto owns the network envelope;
    /// cardstock owns the widget schema; both crates live
    /// independently.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImageRef {
    pub image_id: String,
    pub blob_url: String,
    pub sha256_hex: String,
    pub byte_len: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FirmwareUpdate {
    pub version: String,
    pub blob_url: String,
    pub sha256_hex: String,
    pub byte_len: u64,
    #[serde(default)]
    pub revoke: bool,
}

// ── Body of /ack ──

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceAck {
    pub image_id: String,
    pub phase: AckPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_mv: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rssi_dbm: Option<i16>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AckPhase {
    Received,
    Applied,
    Failed,
}

