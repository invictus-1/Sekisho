// SPDX-License-Identifier: GPL-3.0-only

//! What can go wrong in Sekisho: a number that never changes, where it was, what happened, what to try.
//! These words are all the problem log ever says (see `problems.rs`). Never which program used the camera, never the name of a
//! picture, a folder or a camera, and nothing about a wrong password or about when the pictures were opened.
pub const APP: &str = "Sekisho";
/// Sekisho's own source files, the only names an entry may give as its place. A test compares them with the folders in `SOURCES`.
pub const FILES: &[&str] = &[
    "access.rs", "cam.rs", "folders.rs", "gfx.rs", "hand.rs", "install.rs", "made.rs", "main.rs", "page.rs", "path.rs", "pics.rs", "play.rs", "problem_list.rs", "problems.rs", "problems_test.rs", "seal.rs",
    "setup_page.rs", "setup_window.rs", "shelf.rs", "store.rs", "stream.rs", "theme.rs", "trouble.rs", "who.rs", "words.rs", "words_list.rs",
];
#[cfg(test)]
pub const SOURCES: &[&str] = &["src"];

crate::problems! {
    Crash = 1, "Inside Sekisho", "Something failed that shouldn't have.", "If it keeps happening, copy the report and send it to whoever helps you with Sekisho.";
    ClosedUnexpectedly = 2, "The last time Sekisho ran", "It ended without closing. It crashed, or it was ended from outside, in Task Manager for example.", "If it keeps happening, look for other entries around the same time.";
    Page = 3, "Sekisho's window", "It couldn't be drawn.", "Open it again. If it keeps happening, copy the report and send it to whoever helps you with Sekisho.";
    GateSilent = 10, "The gate", "It didn't answer, so Sekisho couldn't tell whether camera and microphone were protected.", "Restart the PC. If that doesn't help, install Sekisho again.";
    GateStuck = 11, "The gate", "Camera or microphone didn't go off.", "Restart the PC. The page Gate says what is still on.";
    Ask = 12, "Opening the gate", "Windows couldn't ask for your yes.", "Try it again. If it stays like that, install Sekisho again.";
    Refused = 13, "Opening the gate", "The gate didn't open after your yes.", "Restart the PC, then try it again.";
    Camera = 20, "The camera", "It couldn't be started, or it stopped by itself.", "Close other programs that use it, or unplug it and plug it in again.";
    Save = 21, "Saving a picture or a video", "It failed.", "Is there room on the drive? An antivirus may also have stopped it.";
    Settings = 30, "Your settings", "They couldn't be saved.", "Is there room on the drive with Windows? An antivirus may also have stopped it.";
    KeyFile = 40, "The key file of the pictures", "It couldn't be read or saved.", "Is the drive with your pictures there, and is there room on it? If the file is gone, put it back from a copy.";
    Folders = 41, "The list of the folders", "It couldn't be read or saved.", "Is there room on the drive with your pictures?";
    CopyOut = 42, "Copying out of Sekisho", "It failed.", "Is there room on the drive?";
    Bin = 43, "Putting something into the bin", "It failed.", "Another program may have it open. Try it again later.";
    Show = 44, "Showing a picture or a video", "It failed.", "The file may be damaged. If you have a copy of it, put that one in its place.";
    Clipboard = 50, "Copying the report", "Windows' clipboard didn't work.", "Another program may be using it. Try it again.";
}
