// SPDX-License-Identifier: GPL-3.0-only

//! Sekisho: the camera and the microphone are switched off until somebody at the PC opens the gate.
//! `gate` decides, without knowing Windows. Everything that only Windows has is in `win`.
pub mod gate;
#[cfg(windows)]
pub mod win;
