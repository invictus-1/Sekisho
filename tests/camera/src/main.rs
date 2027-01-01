use fakecam::*;
mod mic;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(5u64);
    match a.get(1).map(String::as_str) {
        Some("make") => make(n(2)),
        Some("read") => say(&a[4], &read(n(2) as u32, n(3))),
        Some("dev") => dev(n(2)),
        Some("headset") => sound(n(2), true),
        Some("microphone") => sound(n(2), false),
        Some("mic") => say(&a[4], &mic::read(n(2), &a[3])),
        Some("off") => mic::off(&a[2]),
        Some("who") => mic::who(n(2), &a[3]),
        Some("watch") => watch(n(2)),
        _ => println!("make s | dev s | headset s | microphone s | read share s label | watch s | mic s name label | who s name | off id"),
    }
}
fn say(l: &str, t: &str) { println!("{l}: {t}"); }
