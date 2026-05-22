//! paperanywhere-proto — wire types shared by backend and firmware.
//!
//! This crate is `no_std + alloc` so the same definitions compile for both the
//! Rust backend (`std`) and the esp-rs firmware (`no_std`). When the `std`
//! feature is enabled (the default for backend), `String` and `Vec` come from
//! `std`; on firmware they come from `alloc`.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::string::String;
use serde::{Deserialize, Serialize};

mod ids;
mod messages;
mod panel;
mod power;
pub mod provisioning;
mod state;

pub use ids::*;
pub use messages::*;
pub use panel::*;
pub use power::*;
pub use provisioning::{ProvBlob, ProvError};
pub use state::{
    AckPhase, DeviceAck, DeviceIdentity, DeviceRegistration, DeviceState, FirmwareUpdate, ImageRef,
};

/// Protocol version advertised in `ServerMsg::Hello`. Bump on breaking changes.
pub const PROTOCOL_VERSION: u16 = 1;

/// Convenience timestamp newtype — unix seconds. Wider than `u32` to outlast 2038.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnixSeconds(pub i64);

/// Firmware-side log line surfaced through `DeviceMsg::Log`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

/// Reason the device woke up. Recorded in the audit log with each `Hello`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WakeReason {
    PowerOn,
    DeepSleepTimer,
    Button,
    Reset,
    Other,
}

/// SHA-256 digest as a 32-byte hex string. Fixed-width to keep wire size predictable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Sha256Hex(pub String);
