// SPDX-License-Identifier: GPL-3.0-only

//! Sekisho-gate.exe: the service, and the few words that set it up, ask it and take it away.
#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use sekisho::win::{pipe, record, service, setup, with_rights};
    let a: Vec<String> = std::env::args().skip(1).collect(); let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let end = |ok: bool, said: &str| { if ok { println!("{said}"); } else { eprintln!("{said}"); } std::process::ExitCode::from(!ok as u8) };
    const YES: &str = "This needs an administrator's yes.";
    match a[..] {
        ["service"] => end(service::run(), ""),
        ["status"] | ["close"] | ["close", _] | ["open", _, _] => match pipe::ask(&a.join(" ")).as_deref() { None => end(false, "The gate doesn't answer."), Some("no") => end(false, YES), Some("what") => end(false, "The gate doesn't know that."), Some(s) => end(true, s) },
        // Only looks: what the gate would switch off here.
        ["list"] => { for k in sekisho::gate::KINDS { for i in sekisho::win::devices::here(k) { println!("{} {:?} {i}", k.name(), sekisho::win::devices::stands(&i)); } } end(true, "Nothing was changed.") }
        ["install" | "uninstall" | "give-back"] if !with_rights() => end(false, YES),
        ["install"] => match setup::install(None) { Ok(()) => end(true, "The gate is there, and closed."), Err(e) => end(false, e) },
        ["uninstall"] => match setup::uninstall() { Ok(()) => end(true, "Everything is switched on again, and the gate is gone."), Err(l) => end(false, &format!("Not everything came back, so nothing was taken away:\n{}", l.join("\n"))) },
        ["give-back"] => { if !service::stop() { return end(false, "The service doesn't stop."); } let l = record::give_back(); if l.is_empty() { end(true, "Everything is switched on again.") } else { end(false, &format!("Still off:\n{}", l.join("\n"))) } }
        _ => end(false, "sekisho-gate list | status | close [camera|microphone] | open camera|microphone|both <minutes> | install | uninstall | give-back"),
    }
}
#[cfg(not(windows))]
fn main() { eprintln!("The gate is for Windows so far."); }
