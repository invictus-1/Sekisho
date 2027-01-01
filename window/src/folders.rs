// SPDX-License-Identifier: GPL-3.0-only

//! Folders of the locked pictures. They exist only in one list, which is locked like a picture: on the drive all files lie side by side, and nobody
//! sees a name. To move a thousand pictures is one small write. Without the list no picture is lost, they only lie side by side again.
use crate::{seal::{self, Front, Public, Sealed, Secret}, words::tr}; use std::{collections::{BTreeMap, HashMap, HashSet}, fs, io::{Read, Write}, path::Path};

pub const FILE: &str = "folders.locked";
/// The one that holds everything.
pub const TOP: u32 = 0;
const DEEP: usize = 20; const MANY: usize = 20_000;
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Folders { /** In which one it lies, and its name. */ all: BTreeMap<u32, (u32, String)>, /** By the file's own name. Of files that are gone too: one that comes back from the bin lies where it was. */ of: HashMap<String, u32> }
impl Folders {
    pub fn read(d: &Path, s: &Secret) -> Result<Folders, String> {
        let p = d.join(FILE); if !p.exists() { return Ok(Folders::default()); } let bad = || tr("The list of your folders can't be read. All pictures are still here, side by side.").to_string(); let (mut f, _) = Sealed::open(&p, s).map_err(|_| bad())?; let mut t = zeroize::Zeroizing::new(String::new()); f.read_to_string(&mut t).map_err(|_| bad())?; Folders::from(&t).ok_or_else(bad)
    }
    fn from(t: &str) -> Option<Folders> {
        let mut o = Folders::default(); let mut l = t.lines(); if l.next()? != "folders=1" { return None; }
        for l in l { let (k, v) = l.split_once('=')?; let (id, v) = v.split_once(' ')?; let id = id.parse().ok()?; match k { "folder" => { let (up, name) = v.split_once(' ')?; if id == u32::MAX || o.all.len() >= MANY { return None; } if id != TOP { o.all.insert(id, (up.parse().ok()?, name.into())); } } "in" => { o.of.insert(v.into(), id); } _ => {} } }
        // One that lies nowhere, or in itself, comes to the top.
        for id in o.all.keys().copied().collect::<Vec<_>>() { let (mut at, mut n) = (id, 0); while at != TOP && n <= DEEP * 2 { at = o.all.get(&at).map_or(u32::MAX, |f| f.0); if at == u32::MAX { break; } n += 1; } if at != TOP { o.all.get_mut(&id)?.0 = TOP; } } Some(o)
    }
    fn text(&self) -> String { let mut o = String::from("folders=1\n"); for (i, (up, n)) in &self.all { o += &format!("folder={i} {up} {n}\n"); } for (f, i) in &self.of { o += &format!("in={i} {f}\n"); } o }
    /// Beside it first, then in its place: whoever pulls the plug has the old list or the new one.
    pub fn write(&self, d: &Path, to: &Public) -> Result<(), String> {
        let part = d.join(format!("unfinished {}", seal::name()?)); let r = (|| { let mut s = Sealed::new(&part, to)?; s.write_all(self.text().as_bytes()).and_then(|_| s.finish(&Front::default())).map_err(|e| e.to_string())?; drop(s); fs::rename(&part, d.join(FILE)).map_err(|e| e.to_string()) })();
        r.map_err(|_| { let _ = fs::remove_file(&part); tr("The folders couldn't be saved. Is the drive full?").into() })
    }
    pub fn of(&self, file: &str) -> u32 { self.of.get(file).copied().filter(|i| self.all.contains_key(i)).unwrap_or(TOP) }
    pub fn name(&self, id: u32) -> &str { self.all.get(&id).map_or(tr("Pictures"), |f| &f.1) }
    pub fn up(&self, id: u32) -> u32 { self.all.get(&id).map_or(TOP, |f| f.0) }
    pub fn there(&self, id: u32) -> bool { id == TOP || self.all.contains_key(&id) }
    /// Those that lie in this one, by name.
    pub fn under(&self, id: u32) -> Vec<u32> { let mut v: Vec<_> = self.all.iter().filter(|f| f.1.0 == id).map(|f| (f.1.1.to_lowercase(), *f.0)).collect(); v.sort(); v.into_iter().map(|f| f.1).collect() }
    /// From the top down to this one.
    pub fn way(&self, mut id: u32) -> Vec<u32> { let mut v = vec![]; while id != TOP && v.len() <= DEEP * 2 { v.push(id); id = self.up(id); } v.push(TOP); v.reverse(); v }
    /// This one and all in it, however deep.
    pub fn inside(&self, ids: impl IntoIterator<Item = u32>) -> HashSet<u32> { let mut o = HashSet::new(); let mut v: Vec<u32> = ids.into_iter().collect(); while let Some(i) = v.pop() { if o.insert(i) { v.extend(self.all.iter().filter(|f| f.1.0 == i).map(|f| *f.0)); } } o }
    /// All of them as they lie in each other, and how deep.
    pub fn tree(&self) -> Vec<(u32, usize)> { let mut o = vec![]; let mut v = vec![(TOP, 0)]; while let Some((i, n)) = v.pop() { o.push((i, n)); v.extend(self.under(i).into_iter().rev().map(|k| (k, n + 1))); } o }
    fn good(&self, name: &str, up: u32, me: u32) -> Result<String, String> {
        let n: String = name.trim().chars().filter(|c| !c.is_control()).collect(); if n.is_empty() { return Err(tr("It needs a name.").into()); } if n.chars().count() > 80 { return Err(tr("That name is too long.").into()); }
        if self.all.iter().any(|f| *f.0 != me && f.1.0 == up && f.1.1.to_lowercase() == n.to_lowercase()) { return Err(tr("There is one with this name already.").into()); } Ok(n)
    }
    pub fn add(&mut self, up: u32, name: &str) -> Result<u32, String> { let n = self.good(name, up, TOP)?; if self.way(up).len() > DEEP { return Err(tr("That is too deep.").into()); } let id = self.all.keys().last().map_or(1, |i| i + 1); if id == u32::MAX || self.all.len() >= MANY { return Err(tr("There are too many folders.").into()); } self.all.insert(id, (up, n)); Ok(id) }
    pub fn call(&mut self, id: u32, name: &str) -> Result<(), String> { let n = self.good(name, self.up(id), id)?; if let Some(f) = self.all.get_mut(&id) { f.1 = n; } Ok(()) }
    /// Files and folders go into another one. What has the same name there gets a number.
    pub fn put(&mut self, files: impl IntoIterator<Item = String>, ids: &HashSet<u32>, to: u32) -> Result<(), String> {
        if self.inside(ids.iter().copied()).contains(&to) { return Err(tr("A folder can't go into itself.").into()); } let low = ids.iter().map(|i| { let all = self.inside([*i]); all.iter().map(|k| self.way(*k).len()).max().unwrap_or(0) + 1 - self.way(*i).len() }).max().unwrap_or(0); if self.way(to).len() + low > DEEP + 1 { return Err(tr("That is too deep.").into()); }
        for i in ids { if self.up(*i) == to { continue; } let was = self.name(*i).to_string(); let n = (1..).map(|n| if n == 1 { was.clone() } else { format!("{was} ({n})") }).find(|n| !self.all.values().any(|f| f.0 == to && f.1.to_lowercase() == n.to_lowercase())).unwrap_or(was); if let Some(f) = self.all.get_mut(i) { *f = (to, n); } }
        for f in files { if to == TOP { self.of.remove(&f); } else { self.of.insert(f, to); } } Ok(())
    }
    /// Only the folders go: what lies in them, folders too, comes to this one. Of files that are gone as well, should they come back.
    pub fn melt(&mut self, ids: &HashSet<u32>, to: u32) -> Result<(), String> {
        let low: HashSet<u32> = self.all.iter().filter(|f| ids.contains(&f.1.0) && !ids.contains(f.0)).map(|f| *f.0).collect(); let f: Vec<_> = self.of.iter().filter(|f| ids.contains(f.1)).map(|f| f.0.clone()).collect(); for i in ids { self.all.remove(i); } self.put(f, &low, to)
    }
    /// The folders go, with those in them. Files that still are there come to the top.
    pub fn drop(&mut self, ids: &HashSet<u32>) { for i in self.inside(ids.iter().copied()) { self.all.remove(&i); } let all = &self.all; self.of.retain(|_, i| all.contains_key(i)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn in_each_other() {
        let mut f = Folders::default(); let a = f.add(TOP, " Trips ").unwrap(); let b = f.add(a, "Sea = blue, 海").unwrap(); let c = f.add(TOP, "work").unwrap(); assert_eq!((f.name(a), f.up(b), f.way(b)), ("Trips", a, vec![TOP, a, b])); assert!(f.add(TOP, "TRIPS").is_err() && f.add(TOP, " \n").is_err() && f.call(c, "trips").is_err()); f.call(c, "Work").unwrap();
        f.put(["1".to_string(), "2".into()], &HashSet::new(), b).unwrap(); assert_eq!((f.of("1"), f.of("2"), f.of("3")), (b, b, TOP)); let g = f.add(c, "Trips").unwrap(); assert!(f.put([], &HashSet::from([a]), b).is_err() && f.put([], &HashSet::from([a]), a).is_err()); f.put([], &HashSet::from([a]), c).unwrap(); assert_eq!((f.name(a), f.way(b), f.tree()), ("Trips (2)", vec![TOP, c, a, b], vec![(TOP, 0), (c, 1), (g, 2), (a, 2), (b, 3)]));
        assert_eq!(Folders::from(&f.text()).unwrap(), f); f.drop(&HashSet::from([a])); assert_eq!((f.of("1"), f.under(c), f.there(b)), (TOP, vec![g], false));
        // Only the folder: what was in it lies one higher, and a folder of the same name keeps its own.
        let mut m = Folders::default(); let a = m.add(TOP, "A").unwrap(); let b = m.add(a, "B").unwrap(); let c = m.add(b, "b").unwrap(); let e = m.add(a, "c").unwrap(); m.put(["1".to_string()], &HashSet::new(), b).unwrap(); m.put(["2".to_string()], &HashSet::new(), c).unwrap(); let mut n = m.clone(); n.melt(&HashSet::from([b]), a).unwrap(); assert_eq!((n.of("1"), n.of("2"), n.up(c), n.name(c), n.there(b)), (a, c, a, "b", false)); m.melt(&HashSet::from([a]), TOP).unwrap(); assert_eq!((m.up(b), m.up(e), m.of("1"), m.there(a)), (TOP, TOP, b, false)); m.melt(&HashSet::from([b, e]), TOP).unwrap(); assert_eq!((m.of("1"), m.of("2"), m.under(TOP)), (TOP, c, vec![c]));
        let mut at = TOP; for n in 0..DEEP { at = f.add(at, &n.to_string()).unwrap(); } assert!(f.add(at, "x").is_err() && f.put([], &HashSet::from([c]), at).is_err());
        // In a circle, or nowhere: they come to the top. Rubbish is refused.
        let f = Folders::from("folders=1\nfolder=1 2 a\nfolder=2 1 b\nfolder=3 9 c\nin=3 x\n").unwrap(); assert!(f.way(1).len() < 4 && f.way(2).len() < 4 && f.up(3) == TOP && f.tree().len() == 4); assert!(Folders::from("folders=1\nfolder=4294967295 0 a\n").is_none() && Folders::from("x").is_none() && Folders::from("folders=1\nfolder=x").is_none());
    }
    #[test] fn on_the_drive() {
        let d = seal::tests::dir("folders"); let s = Secret::new().unwrap(); assert_eq!(Folders::read(&d, &s).unwrap(), Folders::default()); let mut f = Folders::default(); let a = f.add(TOP, "nobody reads this").unwrap(); f.put((0..3000).map(|i| format!("{i:024}.sekisho")), &HashSet::new(), a).unwrap(); f.write(&d, &s.public()).unwrap(); f.write(&d, &s.public()).unwrap(); assert_eq!(Folders::read(&d, &s).unwrap(), f);
        let b = fs::read(d.join(FILE)).unwrap(); assert!(!b.windows(6).any(|w| w == b"nobody" || w == b"folder")); assert_eq!(fs::read_dir(&d).unwrap().count(), 1); assert!(Folders::read(&d, &Secret::new().unwrap()).is_err()); fs::write(d.join(FILE), &b[..b.len() / 2]).unwrap(); assert!(Folders::read(&d, &s).is_err()); fs::remove_dir_all(&d).unwrap();
    }
}
