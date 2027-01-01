// SPDX-License-Identifier: GPL-3.0-only

//! Cameras and microphones as Windows' device manager sees them: find them, switch them off for good, switch them on again.
use super::{text, texts, wide};
use crate::gate::{Kind, Stands};
use windows_sys::{core::GUID, Win32::{Devices::{DeviceAndDriverInstallation::*, Properties::DEVPROP_TYPE_STRING}, Foundation::DEVPROPKEY, System::Registry::REG_DWORD}};

const CAMERA: &str = "{ca3e7ab9-b4c3-4ae6-8251-579ef933890f}";
/// Older cameras are in the class of scanners, which are left alone.
const IMAGE: &str = "{6bdd1fc6-810f-11d0-bec7-08002be2092f}";
const SOUND_END: &str = "{c166523c-fe0c-4a94-a586-f1a80cfbbf3e}";
const VIDEO: [GUID; 3] = [GUID::from_u128(0xe5323777_f976_4f5b_9b55_b94699c46e44), GUID::from_u128(0x24e552d7_6523_47f7_a647_d3465bf1f5ca), GUID::from_u128(0x6994ad05_93ef_11d0_a3cc_00a0c9223196)];
/// The device something unplugged was last part of.
const LAST_PARENT: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 10 };

fn ids(class: &str, unplugged_too: bool) -> Vec<String> {
    let (f, flags) = (wide(class), CM_GETIDLIST_FILTER_CLASS | if unplugged_too { 0 } else { CM_GETIDLIST_FILTER_PRESENT });
    for _ in 0..3 { unsafe {
        let mut n = 0; if CM_Get_Device_ID_List_SizeW(&mut n, f.as_ptr(), flags) != CR_SUCCESS { return vec![]; }
        let mut b = vec![0u16; n as usize + 256];
        match CM_Get_Device_ID_ListW(f.as_ptr(), b.as_mut_ptr(), b.len() as u32, flags) { CR_SUCCESS => return texts(&b), CR_BUFFER_SMALL => continue, _ => return vec![] }
    } }
    vec![]
}
/// Whether the device says of itself that it can do this, switched on or not.
fn can(id: &str, what: &GUID) -> bool { let (w, mut n) = (wide(id), 0); unsafe { CM_Get_Device_Interface_List_SizeW(&mut n, what, w.as_ptr(), CM_GET_DEVICE_INTERFACE_LIST_ALL_DEVICES) == CR_SUCCESS && n > 1 } }
/// The device, or why not.
fn seek(id: &str, flags: u32) -> Result<u32, u32> { let (w, mut d) = (wide(id), 0); match unsafe { CM_Locate_DevNodeW(&mut d, w.as_ptr(), flags) } { CR_SUCCESS => Ok(d), e => Err(e) } }
fn find(id: &str, flags: u32) -> Option<u32> { seek(id, flags).ok() }
fn id_of(d: u32) -> Option<String> { let mut b = [0u16; 201]; (unsafe { CM_Get_Device_IDW(d, b.as_mut_ptr(), b.len() as u32, 0) } == CR_SUCCESS).then(|| text(&b)) }
fn records(id: &str) -> bool { let i = id.to_ascii_uppercase(); i.starts_with(r"SWD\MMDEVAPI\{0.0.1.") }

/// The device a sound end is part of, plugged in or not.
fn part_of(end: &str) -> Option<String> { unsafe {
    if let Some(d) = find(end, CM_LOCATE_DEVNODE_NORMAL) { let mut up = 0; return if CM_Get_Parent(&mut up, d, 0) == CR_SUCCESS { id_of(up) } else { None }; }
    let (d, mut kind, mut b) = (find(end, CM_LOCATE_DEVNODE_PHANTOM)?, 0, [0u16; 201]); let mut n = size_of_val(&b) as u32;
    (CM_Get_DevNode_PropertyW(d, &LAST_PARENT, &mut kind, b.as_mut_ptr() as _, &mut n, 0) == CR_SUCCESS && kind == DEVPROP_TYPE_STRING).then(|| text(&b))
} }
/// What has to go off so this microphone hears nothing. A device that only records goes off as a whole, which also ends
/// recordings that already run. Where Windows knows a speaker or headphones on it too, even unplugged ones, only the
/// microphone's own part. What a device says it can do is no help: a laptop's microphone called itself a speaker as well.
fn microphone(end: &str, speakers: &[String]) -> String {
    let whole = part_of(end).filter(|i| { let u = i.to_ascii_uppercase(); !u.starts_with(r"SWD\MMDEVAPI") && !u.starts_with(r"HTREE\") && !u.starts_with(r"ROOT\MMDEVAPI") });
    match whole { Some(w) if !speakers.iter().any(|s| s.eq_ignore_ascii_case(&w)) => w, _ => end.into() }
}

/// Only the microphone's own part of something that also plays. Whether Windows refuses while somebody listens there isn't
/// certain, so the sound always stops first for these.
pub fn part(id: &str) -> bool { records(id) }
/// All that are plugged in now.
pub fn here(k: Kind) -> Vec<String> {
    let mut v: Vec<String> = match k {
        Kind::Camera => ids(CAMERA, false).into_iter().chain(ids(IMAGE, false).into_iter().filter(|i| VIDEO.iter().any(|v| can(i, v)))).collect(),
        Kind::Microphone => { let speakers: Vec<String> = ids(SOUND_END, true).iter().filter(|i| !records(i)).filter_map(|i| part_of(i)).collect(); ids(SOUND_END, false).iter().filter(|i| records(i)).map(|i| microphone(i, &speakers)).collect() }
    };
    v.sort(); v.dedup(); v
}
pub fn stands(id: &str) -> Stands {
    let Some(d) = find(id, CM_LOCATE_DEVNODE_NORMAL) else { return Stands::Away };
    let (mut s, mut p) = (0, 0);
    if unsafe { CM_Get_DevNode_Status(&mut s, &mut p, d, 0) } != CR_SUCCESS { return Stands::Away; }
    if s & DN_HAS_PROBLEM != 0 && p == CM_PROB_DISABLED { Stands::Off } else { Stands::On }
}
/// Off, also after a restart. True once it really is off.
pub fn off(id: &str) -> bool { if let Some(d) = find(id, CM_LOCATE_DEVNODE_NORMAL) { unsafe { CM_Disable_DevNode(d, CM_DISABLE_PERSIST | CM_DISABLE_UI_NOT_OK); } } stands(id) != Stands::On }
/// On again. One that isn't plugged in gets its mark "switched off" taken away, so it works when it comes back.
/// True when nothing of ours is left on it.
pub fn on(id: &str) -> bool {
    if let Some(d) = find(id, CM_LOCATE_DEVNODE_NORMAL) { unsafe { CM_Enable_DevNode(d, 0); } return stands(id) != Stands::Off && !marked(d); }
    // Forgotten altogether, or never a device. Any other answer means: not back yet, so its note stays.
    let d = match seek(id, CM_LOCATE_DEVNODE_PHANTOM) { Ok(d) => d, Err(e) => return matches!(e, CR_NO_SUCH_DEVNODE | CR_INVALID_DEVICE_ID) };
    if marked(d) { let Some(f) = flags(d) else { return false }; let f = f & !(CONFIGFLAG_DISABLED as u32); unsafe { CM_Set_DevNode_Registry_PropertyW(d, CM_DRP_CONFIGFLAGS, &f as *const u32 as _, 4, 0); } }
    !marked(d)
}
/// After a refusal Windows notes "off" for the next start, and that note may stand in the way of the next try.
pub fn unmark(id: &str) { if let Some(d) = find(id, CM_LOCATE_DEVNODE_NORMAL) { if marked(d) { unsafe { CM_Enable_DevNode(d, 0); } } } }
/// Nothing when Windows couldn't say.
fn flags(d: u32) -> Option<u32> { let (mut f, mut t, mut n) = (0u32, 0, 4); let r = unsafe { CM_Get_DevNode_Registry_PropertyW(d, CM_DRP_CONFIGFLAGS, &mut t, &mut f as *mut u32 as _, &mut n, 0) }; match r { CR_SUCCESS if t == REG_DWORD => Some(f), CR_NO_SUCH_VALUE => Some(0), _ => None } }
fn marked(d: u32) -> bool { flags(d).is_none_or(|f| f & CONFIGFLAG_DISABLED as u32 != 0) }
