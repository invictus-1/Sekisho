// SPDX-License-Identifier: GPL-3.0-only

//! Locked pictures. Nothing in here knows about the window or about Windows.
//!
//! Every file is locked with the public half of a key, and only its secret half opens it. So taking a picture never asks for the
//! password, and a program that got into this one while it is locked finds nothing in it that could open the older ones.
//! The secret half is never written down as it is, only sealed twice: with the password and with the recovery key.
//!
//! A file: the mark (8 bytes), a public key made for this file alone (33), room up to 64. Then slots of the same size, each with
//! 12 random bytes, 65536 bytes sealed with AES-256-GCM, and 16 that prove nobody changed them. The first slot says what it is, how long
//! it is, and holds a small picture of it. Each slot is bound to its place. The key comes from both keys (ECDH on P-256, HKDF-SHA-256).
//! Version 1 stays readable for good: `an_old_one_still_opens`.
use argon2::{Algorithm, Argon2, Block, Params, Version}; use p256::{elliptic_curve::{point::AffineCoordinates, sec1::ToEncodedPoint}, PublicKey, SecretKey}; use ring::{aead::*, hkdf, hmac, rand::{SecureRandom, SystemRandom}};
use crate::{fill, words::{key, tr}}; use std::{fs::{File, OpenOptions}, io::{self, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}}; use zeroize::Zeroizing;

const MARK: &[u8; 8] = b"SEKISHO\x01"; const HEAD: u64 = 64; const PIECE: usize = 65_536; const SLOT: u64 = (12 + PIECE + 16) as u64;
/// How the files end, and what the sealed key is called.
pub const EXT: &str = "sekisho"; pub const KEY: &str = "key.txt"; const ASIDE: &str = "key, other";
/// It has to stand up to somebody who has the files and all the time in the world.
pub const SHORTEST: usize = 10;
pub type Res<T> = Result<T, String>;
const DAMAGED: &str = key("The key file of the locked pictures is damaged.");

fn random<const N: usize>() -> Res<[u8; N]> { let mut b = [0; N]; SystemRandom::new().fill(&mut b).map_err(|_| tr("Windows gave no random numbers."))?; Ok(b) }
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Option<Vec<u8>> { if s.len() % 2 != 0 || !s.is_ascii() { return None; } (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect() }
/// A name that says nothing about what is in it.
pub fn name() -> Res<String> { Ok(format!("{}.{EXT}", hex(&random::<12>()?))) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Public([u8; 33]);
impl Public { fn read(b: &[u8]) -> Option<Public> { PublicKey::from_sec1_bytes(b).ok()?; Some(Public(b.try_into().ok()?)) } }
/// The half that opens. Wiped from memory when it is let go of.
pub struct Secret(Zeroizing<[u8; 32]>, /** Worked out once: every file that is opened asks for it. */ std::sync::OnceLock<Public>);
impl Secret {
    pub fn new() -> Res<Secret> { for _ in 0..9 { let b = Zeroizing::new(random::<32>()?); if SecretKey::from_slice(&b[..]).is_ok() { return Ok(Secret(b, Default::default())); } } Err(tr("Windows gave no random numbers.").into()) }
    fn key(&self) -> SecretKey { SecretKey::from_slice(&self.0[..]).expect("looked at before") }
    pub fn public(&self) -> Public { *self.1.get_or_init(|| Public(self.key().public_key().to_encoded_point(true).as_bytes().try_into().expect("33 bytes"))) }
    /// What only the two of them can work out (ECDH).
    fn with(&self, other: &[u8]) -> Option<Zeroizing<[u8; 32]>> { let p = PublicKey::from_sec1_bytes(other).ok()?.to_projective() * *self.key().to_nonzero_scalar(); Some(Zeroizing::new(p.to_affine().x().into())) }
    fn signer(&self) -> hmac::Key { hmac::Key::new(hmac::HMAC_SHA256, &stir(&self.0[..], b"sekisho key file", &[])[..]) }
}
struct Long; impl hkdf::KeyType for Long { fn len(&self) -> usize { 32 } }
fn stir(from: &[u8], what: &[u8], more: &[&[u8]]) -> Zeroizing<[u8; 32]> { let mut o = Zeroizing::new([0; 32]); hkdf::Salt::new(hkdf::HKDF_SHA256, what).extract(from).expand(more, Long).and_then(|k| k.fill(&mut o[..])).expect("32 bytes"); o }
fn aead(k: &[u8; 32]) -> LessSafeKey { LessSafeKey::new(UnboundKey::new(&AES_256_GCM, k).expect("32 bytes")) }

// ---- the key file ----
/// What a guess costs: memory in KB, rounds, lanes. A quarter of a gigabyte each.
#[cfg(not(test))] const COST: [u32; 3] = [262_144, 3, 1];
#[cfg(test)] const COST: [u32; 3] = [64, 1, 1];
#[derive(Clone, PartialEq, Debug)]
struct Wrap { cost: [u32; 3], salt: [u8; 16], nonce: [u8; 12], sealed: [u8; 48] }
impl Wrap {
    fn stretch(secret: &str, salt: &[u8], c: [u32; 3]) -> Res<Zeroizing<[u8; 32]>> {
        // A file can claim anything. More than this would only serve to stop the PC.
        if c[0] > 1 << 20 || c[1] > 16 || c[2] > 4 { return Err(tr(DAMAGED).into()); }
        // Asked for first: left to itself it would end the program when there isn't enough.
        let p = Params::new(c[0], c[1], c[2], Some(32)).map_err(|_| tr(DAMAGED))?; let none = || tr("There is not enough memory free to open them."); let mut room: Vec<Block> = vec![]; room.try_reserve_exact(p.block_count()).map_err(|_| none())?; room.resize(p.block_count(), Block::default());
        let mut o = Zeroizing::new([0; 32]); Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into_with_memory(secret.as_bytes(), salt, &mut o[..], &mut room).map_err(|_| none())?; Ok(o)
    }
    fn new(what: &str, word: &str, s: &Secret) -> Res<Wrap> {
        let (salt, nonce) = (random()?, random()?); let k = aead(&*Wrap::stretch(word, &salt, COST)?); let mut b = Zeroizing::new(s.0.to_vec()); let t = k.seal_in_place_separate_tag(Nonce::assume_unique_for_key(nonce), Aad::from(what), &mut b).map_err(|_| tr("The key couldn't be sealed."))?;
        let mut sealed = [0; 48]; sealed[..32].copy_from_slice(&b); sealed[32..].copy_from_slice(t.as_ref()); Ok(Wrap { cost: COST, salt, nonce, sealed })
    }
    /// Nothing: this isn't the right word.
    fn open(&self, what: &str, word: &str) -> Res<Option<Secret>> {
        let k = aead(&*Wrap::stretch(word, &self.salt, self.cost)?); let mut b = Zeroizing::new(self.sealed); let Ok(m) = k.open_in_place(Nonce::assume_unique_for_key(self.nonce), Aad::from(what), &mut b[..]) else { return Ok(None) };
        let mut o = Zeroizing::new([0; 32]); o.copy_from_slice(m); SecretKey::from_slice(&o[..]).map_err(|_| tr(DAMAGED))?; Ok(Some(Secret(o, Default::default())))
    }
    fn write(&self) -> String { format!("{},{},{},{},{},{}", self.cost[0], self.cost[1], self.cost[2], hex(&self.salt), hex(&self.nonce), hex(&self.sealed)) }
    fn read(s: &str) -> Option<Wrap> { let v: Vec<&str> = s.split(',').collect(); let [a, b, c, salt, nonce, sealed] = v[..] else { return None }; Some(Wrap { cost: [a.parse().ok()?, b.parse().ok()?, c.parse().ok()?], salt: unhex(salt)?.try_into().ok()?, nonce: unhex(nonce)?.try_into().ok()?, sealed: unhex(sealed)?.try_into().ok()? }) }
}
#[derive(Clone, PartialEq, Debug)]
pub struct KeyFile { pub public: Public, /** Goes up with every change, so that the newest of two copies is known. */ turn: u64, password: Wrap, recovery: Wrap, /** Made with the secret over all the rest. */ proof: Vec<u8> }
const PASSWORD: &str = "sekisho password"; const RECOVERY: &str = "sekisho recovery";
/// Without dashes, and with the letters that people mix up put right.
pub fn plain(s: &str) -> Zeroizing<String> { Zeroizing::new(s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| match c.to_ascii_uppercase() { 'O' => '0', 'I' | 'L' => '1', 'U' => 'V', c => c }).collect()) }
/// 120 random bits in letters and digits that can't be mistaken for each other.
pub fn recovery() -> Res<Zeroizing<String>> { let b = Zeroizing::new(random::<24>()?); let mut o = Zeroizing::new(String::with_capacity(32)); for (i, b) in b.iter().enumerate() { if i > 0 && i % 4 == 0 { o.push('-'); } o.push(b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"[(b & 31) as usize] as char); } Ok(o) }
impl KeyFile {
    /// Both ways in are made anew. `old`: the one it takes the place of.
    pub fn new(s: &Secret, password: &str, recovery: &str, old: Option<&KeyFile>) -> Res<KeyFile> { let mut k = KeyFile { public: s.public(), turn: old.map_or(1, |o| o.turn.min(1 << 40) + 1), password: Wrap::new(PASSWORD, password, s)?, recovery: Wrap::new(RECOVERY, &plain(recovery), s)?, proof: vec![] }; k.proof = hmac::sign(&s.signer(), k.body().as_bytes()).as_ref().to_vec(); Ok(k) }
    fn body(&self) -> String { format!("public={}\nturn={}\npassword={}\nrecovery={}\n", hex(&self.public.0), self.turn, self.password.write(), self.recovery.write()) }
    /// Nobody changed it since it was made, the public half included.
    pub fn proven(&self, s: &Secret) -> bool { s.public() == self.public && hmac::verify(&s.signer(), self.body().as_bytes(), &self.proof).is_ok() }
    /// With the password or the recovery key. Nothing: it is neither.
    pub fn open(&self, word: &str) -> Res<Option<Secret>> { if let Some(s) = self.password.open(PASSWORD, word)? { return Ok(Some(s)); } let p = plain(word); if p.len() == 24 { self.recovery.open(RECOVERY, &p) } else { Ok(None) } }
    pub fn text(&self) -> String { format!("# The key of the locked pictures of Sekisho, itself locked with your password and with your recovery key.\r\n# Without this file nobody can open them, you included. Keep it together with them, also in a backup.\r\nsekisho=1\n{}proof={}\n", self.body(), hex(&self.proof)) }
    pub fn read(s: &str) -> Res<KeyFile> {
        let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::trim); if get("sekisho").and_then(|v| v.parse::<u32>().ok()).is_some_and(|v| v > 1) { return Err(tr("The locked pictures were made by a newer Sekisho. Update this one to open them.").into()); }
        (|| Some(KeyFile { public: Public::read(&unhex(get("public")?)?)?, turn: get("turn")?.parse().ok()?, password: Wrap::read(get("password")?)?, recovery: Wrap::read(get("recovery")?)?, proof: unhex(get("proof")?)? }))().ok_or(tr(DAMAGED).into())
    }
}
/// The key file and its second copy.
#[derive(Clone, Debug)]
pub struct Keep { pub at: [PathBuf; 2] }
impl Keep {
    /// The newest first. Nothing at all: none was ever made. One that is damaged doesn't matter while the other is whole.
    pub fn read(&self) -> Res<Vec<KeyFile>> {
        let (mut v, mut bad) = (vec![], None); for p in &self.at { let mut s = String::new(); match File::open(p).and_then(|f| f.take(65_536).read_to_string(&mut s)) { Ok(_) => match KeyFile::read(&s) { Ok(k) => v.push(k), Err(e) => bad = Some(e) }, Err(e) if e.kind() == io::ErrorKind::NotFound => {} Err(_) => bad = Some(tr("The key file of the locked pictures can't be read now.").into()) } }
        v.sort_by_key(|k| std::cmp::Reverse(k.turn)); v.dedup(); match bad { Some(e) if v.is_empty() => Err(e), _ => Ok(v) }
    }
    /// The copies that this word opens; of those, the newest that nobody changed. And whether none was without a change.
    pub fn open(&self, word: &str) -> Res<Option<(KeyFile, Secret, bool)>> {
        let mut second = None; for k in self.read()?.into_iter().chain(self.aside()) { if let Some(s) = k.open(word)? { if k.proven(&s) { return Ok(Some((k, s, false))); } second.get_or_insert((k, s, true)); } } Ok(second)
    }
    /// Both copies are there, whole and the same. Only then is a new picture locked with it unasked.
    pub fn whole(&self) -> bool { let v: Vec<_> = self.at.iter().map(|p| std::fs::read_to_string(p).ok().and_then(|s| KeyFile::read(&s).ok())).collect(); v[0].is_some() && v[0] == v[1] }
    /// Key files that another one took the place of.
    fn aside(&self) -> Vec<KeyFile> { let mut v: Vec<KeyFile> = vec![]; for d in self.at.iter().filter_map(|p| p.parent()) { for f in std::fs::read_dir(d).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(ASIDE)).take(20) { let mut s = String::new(); if let Ok(k) = File::open(f.path()).and_then(|f| f.take(65_536).read_to_string(&mut s)).map_err(|e| e.to_string()).and_then(|_| KeyFile::read(&s)) { if !v.contains(&k) { v.push(k); } } } } v }
    /// Another key, or one that can't be read, is never written over: pictures may hang on it that nobody could open any more.
    fn put_aside(p: &Path, k: &KeyFile) -> io::Result<()> { match std::fs::read(p) { Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()), Ok(b) if b.is_empty() || std::str::from_utf8(&b).ok().and_then(|s| KeyFile::read(s).ok()).is_some_and(|o| o.public == k.public) => return Ok(()), _ => {} } std::fs::rename(p, p.with_file_name(format!("{ASIDE} {}.txt", hex(&random::<4>().map_err(io::Error::other)?)))) }
    /// Beside it first, then in its place, and read back: this is the one file that can't be made again.
    pub fn write(&self, k: &KeyFile) -> Res<()> {
        let no = |e: io::Error| { crate::problems::note(crate::problem_list::Problem::KeyFile, &e); fill!("The key file couldn't be saved: {e}", e = e) }; for p in &self.at { if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(no)?; } let n = p.with_extension("new"); let mut f = File::create(&n).map_err(no)?; f.write_all(k.text().as_bytes()).and_then(|_| f.sync_all()).map_err(no)?; drop(f); Keep::put_aside(p, k).map_err(no)?; std::fs::rename(&n, p).map_err(no)?; if std::fs::read_to_string(p).ok().and_then(|s| KeyFile::read(&s).ok()).as_ref() != Some(k) { return Err(tr("The key file wasn't saved properly.").into()); } } Ok(())
    }
}

// ---- one file ----
/// What the first slot says.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Front { /** As it would be called in an ordinary folder. */ pub name: String, /** Seconds since 1970. */ pub at: u64, pub video: bool, pub w: u32, pub h: u32, /** Thousandths of a second. */ pub long: u64, /** Pictures of one burst have the same. */ pub group: String, pub thumb: Vec<u8> }
impl Front {
    fn write(&self, len: u64) -> Zeroizing<Vec<u8>> {
        let c = |s: &str| s.replace(['\r', '\n'], " "); let t = format!("name={}\nat={}\nvideo={}\nsize={},{}\nlong={}\ngroup={}\nlen={len}\n", c(&self.name), self.at, self.video as u8, self.w, self.h, self.long, c(&self.group)); let mut o = Zeroizing::new(vec![0; PIECE]);
        // One that doesn't fit is left out: the picture itself counts.
        let th: &[u8] = if t.len() + 8 + self.thumb.len() <= PIECE { &self.thumb } else { &[] }; o[..4].copy_from_slice(&(t.len() as u32).to_le_bytes()); o[4..8].copy_from_slice(&(th.len() as u32).to_le_bytes()); o[8..8 + t.len()].copy_from_slice(t.as_bytes()); o[8 + t.len()..8 + t.len() + th.len()].copy_from_slice(th); o
    }
    fn read(b: &[u8]) -> Option<(Front, u64)> {
        let n = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize; let (t, th) = (n(0), n(4)); let s = std::str::from_utf8(b.get(8..8usize.checked_add(t)?)?).ok()?; let mut o = Front { thumb: b.get(8 + t..(8 + t).checked_add(th)?)?.to_vec(), ..Front::default() }; let mut len = None;
        for l in s.lines() { let Some((k, v)) = l.split_once('=') else { continue }; match k { "name" => o.name = v.into(), "at" => o.at = v.parse().ok()?, "video" => o.video = v == "1", "size" => { let (w, h) = v.split_once(',')?; (o.w, o.h) = (w.parse().ok()?, h.parse().ok()?); } "long" => o.long = v.parse().ok()?, "group" => o.group = v.into(), "len" => len = v.parse().ok(), _ => {} } } Some((o, len?))
    }
}
/// A file that can be read and written anywhere, like an ordinary one. On the drive there is never anything but sealed pieces.
pub struct Sealed { f: File, k: LessSafeKey, len: u64, at: u64, /** The piece in `b`. */ now: Option<u64>, b: Zeroizing<Vec<u8>>, dirty: bool, /** So many pieces are on the drive. */ have: u64, write: bool }
fn changed() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, tr("It was damaged or changed.")) }
impl Sealed {
    fn file(f: File, shared: &[u8], eph: &[u8], to: &[u8], write: bool) -> Sealed { Sealed { f, k: aead(&*stir(shared, b"sekisho file 1", &[eph, to])), len: 0, at: 0, now: None, b: Zeroizing::new(vec![0; PIECE]), dirty: false, have: 0, write } }
    pub fn new(path: &Path, to: &Public) -> Res<Sealed> {
        let own = Secret::new()?; let shared = own.with(&to.0).ok_or(tr(DAMAGED))?; let eph = own.public().0; let no = |e: io::Error| format!("{e}"); let mut f = OpenOptions::new().read(true).write(true).create_new(true).open(path).map_err(no)?;
        let mut h = [0; HEAD as usize]; h[..8].copy_from_slice(MARK); h[8..41].copy_from_slice(&eph); f.write_all(&h).map_err(no)?; Ok(Sealed::file(f, &shared[..], &eph, &to.0, true))
    }
    /// Only to read. It fails if it isn't whole, if anybody changed the front, or if it belongs to another key.
    pub fn open(path: &Path, s: &Secret) -> io::Result<(Sealed, Front)> {
        let mut f = File::open(path)?; let mut h = [0; HEAD as usize]; f.read_exact(&mut h)?; if h[..8] != MARK[..] { return Err(changed()); } let shared = s.with(&h[8..41]).ok_or_else(changed)?; let size = f.metadata()?.len(); let mut o = Sealed::file(f, &shared[..], &h[8..41], &s.public().0, false);
        o.slot(0)?; let (front, len) = Front::read(&o.b).ok_or_else(changed)?; o.len = len; o.have = len.div_ceil(PIECE as u64); if (size - HEAD) / SLOT < o.have + 1 { return Err(changed()); } Ok((o, front))
    }
    pub fn len(&self) -> u64 { self.len }
    fn aad(i: u64) -> Aad<[u8; 16]> { let mut a = [0; 16]; a[..8].copy_from_slice(MARK); a[8..].copy_from_slice(&i.to_le_bytes()); Aad::from(a) }
    /// Reads slot `i` into `b`.
    fn slot(&mut self, i: u64) -> io::Result<()> {
        self.now = None; let mut n = [0; 12]; let mut t = [0; 16]; self.f.seek(SeekFrom::Start(HEAD + i * SLOT))?; self.f.read_exact(&mut n)?; self.f.read_exact(&mut self.b)?; self.f.read_exact(&mut t)?;
        self.k.open_in_place_separate_tag(Nonce::assume_unique_for_key(n), Sealed::aad(i), Tag::from(t), &mut self.b, 0..).map(|_| ()).map_err(|_| { changed() })
    }
    fn put(&mut self, i: u64, b: &[u8]) -> io::Result<()> {
        let n: [u8; 12] = random().map_err(io::Error::other)?; let mut o = Vec::with_capacity(SLOT as usize); o.extend(n); o.extend(b); let t = self.k.seal_in_place_separate_tag(Nonce::assume_unique_for_key(n), Sealed::aad(i), &mut o[12..]).map_err(|_| changed())?; o.extend(t.as_ref()); self.f.seek(SeekFrom::Start(HEAD + i * SLOT))?; self.f.write_all(&o)
    }
    fn flush_(&mut self) -> io::Result<()> { if let (Some(i), true) = (self.now, self.dirty) { let b = std::mem::take(&mut *self.b); let r = self.put(i + 1, &b); *self.b = b; r?; self.have = self.have.max(i + 1); self.dirty = false; } Ok(()) }
    fn go(&mut self, i: u64) -> io::Result<()> {
        if self.now == Some(i) { return Ok(()); } self.flush_()?; if i < self.have { self.slot(i + 1)?; self.now = Some(i); return Ok(()); }
        // Further on than anything was written: what lies between is empty.
        self.now = None; self.b.fill(0); let empty = vec![0; PIECE]; while self.have < i { self.put(self.have + 1, &empty)?; self.have += 1; } self.now = Some(i); self.dirty = self.write; Ok(())
    }
    pub fn resize(&mut self, n: u64) -> io::Result<()> { if n < self.len { self.len = n; } else if n > self.len { self.go((n - 1) / PIECE as u64)?; self.len = n; } Ok(()) }
    /// Everything is on the drive, and the front says so. Before this nobody can open it.
    pub fn finish(&mut self, front: &Front) -> io::Result<()> { self.flush_()?; let b = front.write(self.len); self.put(0, &b)?; self.f.sync_all() }
}
impl Read for Sealed { fn read(&mut self, o: &mut [u8]) -> io::Result<usize> {
    let n = (self.len.saturating_sub(self.at)).min(o.len() as u64) as usize; let mut done = 0; while done < n { let (i, p) = (self.at / PIECE as u64, (self.at % PIECE as u64) as usize); self.go(i)?; let k = (PIECE - p).min(n - done); o[done..done + k].copy_from_slice(&self.b[p..p + k]); done += k; self.at += k as u64; } Ok(done)
} }
impl Write for Sealed {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { if !self.write { return Err(io::ErrorKind::PermissionDenied.into()); } let mut done = 0; while done < b.len() { let (i, p) = (self.at / PIECE as u64, (self.at % PIECE as u64) as usize); self.go(i)?; let k = (PIECE - p).min(b.len() - done); self.b[p..p + k].copy_from_slice(&b[done..done + k]); self.dirty = true; done += k; self.at += k as u64; self.len = self.len.max(self.at); } Ok(done) }
    fn flush(&mut self) -> io::Result<()> { self.flush_() }
}
impl Seek for Sealed { fn seek(&mut self, s: SeekFrom) -> io::Result<u64> { let to = match s { SeekFrom::Start(n) => Some(n), SeekFrom::End(n) => self.len.checked_add_signed(n), SeekFrom::Current(n) => self.at.checked_add_signed(n) }; self.at = to.filter(|n| *n < 1 << 50).ok_or(io::ErrorKind::InvalidInput)?; Ok(self.at) } }

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("sekisho seal {} {n}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn front() -> Front { Front { name: "2027-01-01 10.11.12.jpg".into(), at: 1_798_000_000, video: false, w: 1280, h: 720, long: 0, group: "A burst".into(), thumb: vec![7; 9000] } }
    /// Not looking at the same thing twice: a simple, repeatable "random" stream.
    fn dice(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }
    #[test] fn in_and_out() {
        let d = dir("in"); let s = Secret::new().unwrap(); let p = d.join(name().unwrap()); let what: Vec<u8> = (0..200_000u32).flat_map(|i| i.to_le_bytes()).collect();
        let mut f = Sealed::new(&p, &s.public()).unwrap(); f.write_all(&what).unwrap(); assert!(Sealed::open(&p, &s).is_err(), "not whole yet"); f.finish(&front()).unwrap(); drop(f);
        let (mut f, t) = Sealed::open(&p, &s).unwrap(); assert_eq!((t, f.len()), (front(), 800_000)); let mut o = vec![]; f.read_to_end(&mut o).unwrap(); assert!(o == what); f.seek(SeekFrom::Start(65_530)).unwrap(); let mut o = [0; 20]; f.read_exact(&mut o).unwrap(); assert_eq!(o, what[65_530..65_550]); assert!(f.write(&[1]).is_err()); drop(f);
        // Nothing of it can be read on the drive, not even its name.
        let raw = std::fs::read(&p).unwrap(); for w in [&b"2027-01-01"[..], b"burst", &[7; 12], &what[4000..4016]] { assert!(!raw.windows(w.len()).any(|x| x == w)); }
        assert!(Sealed::open(&p, &Secret::new().unwrap()).is_err(), "another key");
        // One bit anywhere, two pieces exchanged, the end cut off.
        for at in [3, 20, 64 + 5, 64 + 3000, raw.len() - 1, 64 + SLOT as usize + 70] { let mut b = raw.clone(); b[at] ^= 1; std::fs::write(&p, &b).unwrap(); let r = Sealed::open(&p, &s).and_then(|(mut f, _)| f.read_to_end(&mut vec![])); assert!(r.is_err(), "changed at {at}"); }
        let mut b = raw.clone(); let (x, y) = (64 + SLOT as usize, 64 + 2 * SLOT as usize); let one = b[x..y].to_vec(); b.copy_within(y..y + SLOT as usize, x); b[y..y + SLOT as usize].copy_from_slice(&one); std::fs::write(&p, &b).unwrap(); assert!(Sealed::open(&p, &s).unwrap().0.read_to_end(&mut vec![]).is_err()); std::fs::write(&p, &raw[..raw.len() - SLOT as usize]).unwrap(); assert!(Sealed::open(&p, &s).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Made on the day the format was made (1 January 2027). If this fails, pictures that people have can't be opened any more.
    #[test] fn an_old_one_still_opens() {
        let k = KeyFile::read(&std::fs::read_to_string("old/version 1 key.txt").unwrap()).unwrap(); for w in ["made up for good", "made0p7xtestk3y9w0rdqz42"] { let s = k.open(w).unwrap().unwrap(); assert!(k.proven(&s)); let (mut f, t) = Sealed::open(Path::new("old/version 1.sekisho"), &s).unwrap(); assert_eq!((t, f.len()), (front(), 70_000)); let mut o = vec![]; f.read_to_end(&mut o).unwrap(); assert!(o.iter().enumerate().all(|(i, b)| *b == (i % 251) as u8)); }
    }
    /// It made the one above, once. It never writes over it.
    #[test] #[ignore] fn make_an_old_one() { std::fs::create_dir_all("old").unwrap(); let s = Secret::new().unwrap(); let mut f = Sealed::new(Path::new("old/version 1.sekisho"), &s.public()).unwrap(); std::fs::write("old/version 1 key.txt", KeyFile::new(&s, "made up for good", "MADE-0P7X-TEST-K3Y9-W0RD-QZ42", None).unwrap().text()).unwrap(); f.write_all(&(0..70_000).map(|i| (i % 251) as u8).collect::<Vec<_>>()).unwrap(); f.finish(&front()).unwrap(); }
    /// Written here and there as Windows writes a video, against an ordinary piece of memory.
    #[test] fn like_an_ordinary_file() {
        let d = dir("like"); let s = Secret::new().unwrap(); let p = d.join("a"); let mut f = Sealed::new(&p, &s.public()).unwrap(); let mut m: Vec<u8> = vec![]; let mut r = 0x1234_5678_9abc_def1;
        for n in 0..600 { let at = (dice(&mut r) % 400_000) as usize; let k = (dice(&mut r) % if n % 9 == 0 { 90_000 } else { 300 }) as usize; f.seek(SeekFrom::Start(at as u64)).unwrap(); if n % 3 == 0 { let mut o = vec![0; k]; let g = f.read(&mut o).unwrap(); let want = m.get(at..(at + k).min(m.len())).unwrap_or(&[]); assert!(o[..g] == *want, "{n}"); } else if k > 0 { let v: Vec<u8> = (0..k).map(|_| dice(&mut r) as u8).collect(); if m.len() < at + k { m.resize(at + k, 0); } m[at..at + k].copy_from_slice(&v); f.write_all(&v).unwrap(); } }
        f.resize(700_001).unwrap(); m.resize(700_001, 0); f.finish(&Front::default()).unwrap(); let mut o = vec![]; Sealed::open(&p, &s).unwrap().0.read_to_end(&mut o).unwrap(); assert!(o == m);
        let p = d.join("empty"); Sealed::new(&p, &s.public()).unwrap().finish(&Front::default()).unwrap(); assert_eq!(Sealed::open(&p, &s).unwrap().0.read_to_end(&mut vec![]).unwrap(), 0); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn another_key_is_never_written_over() {
        let d = dir("aside"); let keep = Keep { at: [d.join("a").join(KEY), d.join("b").join(KEY)] }; let (s, t) = (Secret::new().unwrap(), Secret::new().unwrap()); let r = recovery().unwrap(); let (a, b) = (KeyFile::new(&s, "the first one", &r, None).unwrap(), KeyFile::new(&t, "the second one", &r, None).unwrap());
        assert!(!keep.whole()); keep.write(&a).unwrap(); assert!(keep.whole()); let opens = |w: &str, s: &Secret| keep.open(w).unwrap().map(|o| o.1.public() == s.public()); let files = || std::fs::read_dir(d.join("a")).unwrap().count();
        // The same key with another password takes its place and leaves nothing of the old password.
        keep.write(&KeyFile::new(&s, "the first one, new", &r, Some(&a)).unwrap()).unwrap(); assert_eq!((files(), opens("the first one", &s)), (1, None));
        keep.write(&b).unwrap(); assert_eq!((files(), opens("the first one, new", &s), opens("the second one", &t), opens("neither", &s)), (2, Some(true), Some(true), None)); assert!(keep.whole());
        std::fs::write(&keep.at[0], "can't be read").unwrap(); assert!(!keep.whole()); keep.write(&b).unwrap(); assert_eq!(files(), 3); assert!(keep.whole()); std::fs::remove_file(&keep.at[1]).unwrap(); assert!(!keep.whole()); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn the_ways_in() {
        let d = dir("key"); let keep = Keep { at: [d.join("a").join(KEY), d.join("b").join(KEY)] }; assert!(keep.read().unwrap().is_empty()); let s = Secret::new().unwrap(); let r = recovery().unwrap(); assert_eq!((r.len(), plain(&r).len()), (29, 24)); let k = KeyFile::new(&s, "made up for this", &r, None).unwrap(); keep.write(&k).unwrap();
        let opens = |w: &str| keep.open(w).unwrap().map(|(_, o, bad)| (o.public() == s.public(), bad)); assert_eq!(opens("made up for this"), Some((true, false))); assert_eq!(opens(&r.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l")), Some((true, false))); assert_eq!(opens("made up for thiz"), None); assert_eq!(opens(""), None);
        // Another password: the old one and the old recovery key open nothing any more.
        let r2 = recovery().unwrap(); let n = KeyFile::new(&s, "another made up", &r2, Some(&k)).unwrap(); keep.write(&n).unwrap(); assert_eq!((opens("made up for this"), opens(&r), opens("another made up"), opens(&r2)), (None, None, Some((true, false)), Some((true, false))));
        // One copy gone, damaged, or older.
        std::fs::write(&keep.at[0], "rubbish").unwrap(); assert_eq!(opens("another made up"), Some((true, false))); std::fs::write(&keep.at[0], k.text()).unwrap(); assert_eq!(keep.read().unwrap()[0], n);
        // Somebody puts in a key of their own, so that new pictures are theirs: that is seen, and the copy that is whole counts.
        let theirs = Secret::new().unwrap().public(); std::fs::write(&keep.at[0], n.text().replace(&hex(&n.public.0), &hex(&theirs.0)).replace("turn=2", "turn=9")).unwrap(); assert_eq!(keep.read().unwrap()[0].public, theirs); let (g, _, bad) = keep.open("another made up").unwrap().unwrap(); assert!(!bad && g == n); std::fs::copy(&keep.at[0], &keep.at[1]).unwrap(); assert_eq!(opens("another made up"), Some((true, true)));
        for p in &keep.at { std::fs::write(p, "rubbish").unwrap(); } assert!(keep.read().is_err() && keep.open("x").is_err()); assert!(KeyFile::read(&n.text().replace("sekisho=1", "sekisho=2")).unwrap_err().contains("newer")); assert!(KeyFile::read(&n.text().replace("password=64,", "password=99999999,")).unwrap().open("x").is_err()); std::fs::remove_dir_all(&d).unwrap();
    }
}
