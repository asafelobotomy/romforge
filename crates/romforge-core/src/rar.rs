//! RAR archives (1.5 to 5, volume sets, solid), read with the pure-Rust
//! `rarchive` crate. Only read: nobody may write RAR (RARLAB's licence), so
//! romforge never makes one, and repacks a RAR into a zip or 7z when asked.
//! Members are streams, never unpacked to disk: the archive is decoded on
//! a thread of its own and each member handed on as it comes.

use std::collections::HashSet;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use rarchive::{Archive, Entry, Sink};

use crate::Error;

fn err(path: &Path, e: impl std::fmt::Display) -> Error {
    Error::Rar(format!("{}: {e}", path.display()))
}

/// Whether a (lower-case) extension is RAR's.
pub fn is_rar(ext: &str) -> bool {
    ext == "rar"
}

/// A volume of a set after the first (`Game.part2.rar`, `Game.r00`): read
/// with the first, never on its own.
pub fn is_later_volume(path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if let Some(stem) = name.strip_suffix(".rar")
        && let Some((_, n)) = stem.rsplit_once(".part")
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
    {
        return n.trim_start_matches('0') != "1";
    }
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    ext.len() == 3 && matches!(ext.as_bytes()[0], b'r' | b's') && ext[1..].bytes().all(|b| b.is_ascii_digit())
}

/// The volumes of the set `first` starts, in order, as far as they are on
/// disk: just `first` for a lone archive. Named as RAR names them
/// (`Game.part1.rar`, `Game.part2.rar`; `Game.rar`, `Game.r00` to `.r99`,
/// then `.s00`).
pub fn volumes(first: &Path) -> Vec<PathBuf> {
    let mut out = vec![first.to_path_buf()];
    let Some(name) = first.file_name().and_then(|n| n.to_str()) else {
        return out;
    };
    let Some(stem) = name
        .len()
        .checked_sub(4)
        .filter(|&i| name.is_char_boundary(i) && name[i..].eq_ignore_ascii_case(".rar"))
        .map(|i| &name[..i])
    else {
        return out;
    };
    let ext = &name[stem.len()..];
    let digits = stem
        .to_ascii_lowercase()
        .rfind(".part")
        .map(|i| (&stem[..i + 5], &stem[i + 5..]))
        .filter(|(_, d)| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()));
    let upper = ext.starts_with(".R");
    let next = |k: usize| match digits {
        Some((prefix, d)) => Some(format!("{prefix}{:0w$}{ext}", k + 1, w = d.len())),
        None if k <= 200 => {
            let letter = b"rs"[(k - 1) / 100] as char;
            let letter = if upper {
                letter.to_ascii_uppercase()
            } else {
                letter
            };
            Some(format!("{stem}.{letter}{:02}", (k - 1) % 100))
        }
        None => None,
    };
    let dir = first.parent().unwrap_or(Path::new(""));
    for k in 1.. {
        match next(k).map(|n| dir.join(n)) {
            Some(p) if p.is_file() => out.push(p),
            _ => break,
        }
    }
    out
}

/// Open an archive whose every file can be read: an encrypted one, or one
/// with a member `rarchive` can't decode, is an error saying why.
fn open(path: &Path) -> Result<Archive, Error> {
    let a = Archive::open(path).map_err(|e| err(path, e))?;
    if a.needs_password() {
        return Err(err(path, "it is encrypted (needs a password)"));
    }
    if let Some((e, why)) = a.unsupported() {
        return Err(err(path, format!("{}: {why}", e.name)));
    }
    Ok(a)
}

fn is_file(e: &Entry) -> bool {
    !e.is_dir && !e.is_link
}

/// Every file in the archive, with its size.
pub fn entries(path: &Path) -> Result<Vec<(String, u64)>, Error> {
    Ok(open(path)?
        .entries()
        .iter()
        .filter(|e| is_file(e))
        .map(|e| (e.name.clone(), e.size))
        .collect())
}

/// One member, at most `cap` bytes (`None` when it's bigger or absent).
pub fn read_member(path: &Path, name: &str, cap: u64) -> Result<Option<Vec<u8>>, Error> {
    let mut out = None;
    for_each(
        path,
        |n, size| n == name && size <= cap,
        |_, _, r| {
            let mut d = Vec::new();
            r.take(cap + 1).read_to_end(&mut d)?;
            out = (d.len() as u64 <= cap).then_some(d);
            Ok(false)
        },
    )?;
    Ok(out)
}

enum Msg {
    Begin(String, u64),
    Data(Vec<u8>),
    End,
}

/// Hands the decoded members over: only the wanted ones (a solid archive
/// decodes the rest too, for what follows them).
struct Bridge {
    tx: SyncSender<Msg>,
    want: HashSet<String>,
    open: bool,
}

fn gone() -> io::Error {
    io::Error::other("no longer read")
}

impl Sink for Bridge {
    fn begin(&mut self, e: &Entry) -> io::Result<bool> {
        self.open = is_file(e) && self.want.contains(&e.name);
        if self.open {
            self.tx
                .send(Msg::Begin(e.name.clone(), e.size))
                .map_err(|_| gone())?;
        }
        Ok(self.open)
    }

    fn data(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.tx.send(Msg::Data(bytes.to_vec())).map_err(|_| gone())
    }

    fn end(&mut self, _: &Entry) -> io::Result<()> {
        if std::mem::take(&mut self.open) {
            self.tx.send(Msg::End).map_err(|_| gone())?;
        }
        Ok(())
    }
}

/// One member's bytes as they arrive. The archive stopping inside it (a
/// bad checksum, a cut file) is an error, never a short member.
struct Member<'a> {
    rx: &'a Receiver<Msg>,
    buf: Vec<u8>,
    at: usize,
    done: bool,
}

impl Read for Member<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.at == self.buf.len() && !self.done {
            match self.rx.recv() {
                Ok(Msg::Data(d)) => (self.buf, self.at) = (d, 0),
                Ok(Msg::End) => self.done = true,
                Ok(Msg::Begin(..)) | Err(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "the archive ends inside this member",
                    ));
                }
            }
        }
        let n = out.len().min(self.buf.len() - self.at);
        out[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// Hand each file `want` takes (by name and size) to `got` as a stream, in
/// archive order; `got` returns whether to go on. What `got` leaves unread
/// of a member is passed over.
pub fn for_each(
    path: &Path,
    mut want: impl FnMut(&str, u64) -> bool,
    mut got: impl FnMut(&str, u64, &mut dyn Read) -> io::Result<bool>,
) -> Result<(), Error> {
    let archive = open(path)?;
    let want: HashSet<String> = archive
        .entries()
        .iter()
        .filter(|e| is_file(e) && want(&e.name, e.size))
        .map(|e| e.name.clone())
        .collect();
    if want.is_empty() {
        return Ok(());
    }
    let (tx, rx) = sync_channel(16);
    std::thread::scope(|s| {
        let decoding = s.spawn(move || {
            archive.extract(&mut Bridge {
                tx,
                want,
                open: false,
            })
        });
        let mut stopped = false;
        let mut result = Ok(());
        while let Ok(msg) = rx.recv() {
            let Msg::Begin(name, size) = msg else { continue };
            let mut member = Member {
                rx: &rx,
                buf: Vec::new(),
                at: 0,
                done: false,
            };
            match got(&name, size, &mut member) {
                Ok(true) => {
                    if io::copy(&mut member, &mut io::sink()).is_err() {
                        break;
                    }
                }
                Ok(false) => {
                    stopped = true;
                    break;
                }
                Err(e) => {
                    result = Err(Error::Io(e));
                    stopped = true;
                    break;
                }
            }
        }
        drop(rx);
        let decoded = decoding
            .join()
            .unwrap_or_else(|_| Err(rarchive::Error::Io(io::Error::other("the RAR reader failed"))));
        result?;
        match decoded {
            Err(_) if stopped => Ok(()),
            Err(e) => Err(err(path, e)),
            Ok(()) => Ok(()),
        }
    })
}

#[cfg(test)]
mod tests;
