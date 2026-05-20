//! Panel capability descriptors — kept on the wire so devices and the server agree
//! on the color mode + packing format for any given image.

use serde::{Deserialize, Serialize};

/// Color/grayscale layout the panel renders. Drives the dither + palette branch
/// in the image pipeline and the byte layout the firmware writes to the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    /// 1 bit per pixel, black/white only.
    Mono1bpp,
    /// 1 bit per pixel + a red plane (Waveshare 4.2" tri-color etc.).
    MonoRed1bpp,
    /// 1 bit per pixel + a yellow plane.
    MonoYellow1bpp,
    /// 2 bits per pixel, 4 grayscale levels (reTerminal E1001 high-quality mode).
    Gray4,
    /// 4 bits per pixel, 16 grayscale levels (reTerminal E1003).
    Gray16,
    /// 7-color ACeP / Spectra-6 palette (reTerminal E1002 / E1004, Waveshare 7.3"/13.3" color).
    Color7,
}

/// How processed bytes are laid out for a given controller. The pipeline emits
/// exactly this layout so firmware can stream chunks directly to the panel without
/// re-packing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackingKind {
    /// 1bpp packed row-major, MSB-first within each byte (most Waveshare BW panels).
    RowMajorMsbFirst1bpp,
    /// 1bpp packed row-major, LSB-first within each byte.
    RowMajorLsbFirst1bpp,
    /// 2bpp packed row-major, big-endian within each byte (reTerminal E1001 Gray4).
    RowMajorBe2bpp,
    /// 4bpp packed row-major, big-endian within each byte (reTerminal E1003 Gray16).
    RowMajorBe4bpp,
    /// 4bpp packed row-major where each pixel is one of the 7 ACeP indices (reTerminal E1002/E1004).
    AcepIndexed4bpp,
}
