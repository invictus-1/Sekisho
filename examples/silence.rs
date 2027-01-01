// SPDX-License-Identifier: GPL-3.0-only
//! For tests/gate.ps1 in the throwaway Windows only: `listened`, `pause` (stays silent) or `back`.
#[cfg(windows)]
fn main() { use sekisho::win::sound::*; let a = std::env::args().nth(1).unwrap_or_default(); let t = std::time::Instant::now(); let r = match a.as_str() { "listened" => listened(), "pause" => pause(), "back" => back(), _ => panic!("listened, pause or back") }; println!("{a} {r} {} ms", t.elapsed().as_millis()); }
#[cfg(not(windows))]
fn main() {}
