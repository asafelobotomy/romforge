//! A game's file as the plain image it holds, read from any place: a file
//! itself, a zip's member, a CSO, ZSO, GCZ, RVZ or Z3DS, a CHD of a DVD or
//! UMD, or a small 7z or RAR member. Compressed ones go forward only,
//! passing over whole blocks where the format can; going back opens them
//! again.

use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

/// The biggest 7z or RAR member read (they are unpacked in memory).
const MAX_PACKED: u64 = 256 << 20;

/// A stream that can pass over bytes, cheaper than reading them where it
/// knows how.
pub(crate) trait Forward: Read {
    fn pass(&mut self, n: u64) -> io::Result<()>;
}

/// Any other stream: read and dropped.
struct Plain<R>(R);

impl<R: Read> Read for Plain<R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}

impl<R: Read> Forward for Plain<R> {
    fn pass(&mut self, n: u64) -> io::Result<()> {
        match io::copy(&mut (&mut self.0).take(n), &mut io::sink())? {
            m if m == n => Ok(()),
            _ => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }
}

impl Forward for BufReader<File> {
    fn pass(&mut self, n: u64) -> io::Result<()> {
        self.seek_relative(i64::try_from(n).map_err(other)?)
    }
}

impl Forward for Cursor<Vec<u8>> {
    fn pass(&mut self, n: u64) -> io::Result<()> {
        self.set_position(self.position().saturating_add(n));
        Ok(())
    }
}

fn other(e: impl ToString) -> io::Error {
    io::Error::other(e.to_string())
}

pub(super) struct Image<'a> {
    path: &'a Path,
    member: &'a str,
    now: Box<dyn Forward>,
    /// Where `now` is, and where the next read is wanted.
    at: u64,
    want: u64,
}

impl<'a> Image<'a> {
    pub fn open(path: &'a Path, member: &'a str) -> io::Result<Self> {
        Ok(Image {
            path,
            member,
            now: open(path, member)?,
            at: 0,
            want: 0,
        })
    }
}

impl Read for Image<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.want < self.at {
            self.now = open(self.path, self.member)?;
            self.at = 0;
        }
        if self.want > self.at {
            self.now.pass(self.want - self.at)?;
            self.at = self.want;
        }
        let n = self.now.read(b)?;
        self.at += n as u64;
        self.want = self.at;
        Ok(n)
    }
}

impl Seek for Image<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.want = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.want.checked_add_signed(n),
            SeekFrom::End(_) => None,
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.want)
    }
}

fn open(path: &Path, member: &str) -> io::Result<Box<dyn Forward>> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let file = || File::open(path).map(BufReader::new);
    match ext.as_str() {
        "chd" => return Ok(Box::new(Chd::open(file()?)?)),
        "zip" if !member.is_empty() => {
            let mut zip = zip::ZipArchive::new(file()?)?;
            let m = zip.by_name(member)?;
            return match crate::cleanup::stream_member(path, &m).map_err(other)? {
                Some(r) => Ok(Box::new(Plain(r))),
                None => Err(io::ErrorKind::Unsupported.into()),
            };
        }
        "rar" if !member.is_empty() => {
            let data = crate::rar::read_member(path, member, MAX_PACKED).map_err(other)?;
            return Ok(Box::new(Cursor::new(data.ok_or(io::ErrorKind::Unsupported)?)));
        }
        "7z" if !member.is_empty() => return Ok(Box::new(Cursor::new(seven(path, member)?))),
        _ if !member.is_empty() => return Err(io::ErrorKind::Unsupported.into()),
        _ => {}
    }
    if let Some(r) = crate::plain::forward(path)? {
        return Ok(r);
    }
    if let Ok(Some(rvz)) = crate::rvz::read::Rvz::open(file()?) {
        return Ok(Box::new(rvz.iso()?));
    }
    if let Some((_, r)) = crate::z3ds::open(file()?)? {
        return Ok(Box::new(Plain(r)));
    }
    Ok(Box::new(file()?))
}

fn seven(path: &Path, member: &str) -> io::Result<Vec<u8>> {
    let mut out = None;
    sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty())
        .map_err(other)?
        .for_each_entries(|e, r| {
            if e.name() != member {
                return Ok(true);
            }
            if e.size() <= MAX_PACKED {
                let mut d = Vec::new();
                r.take(MAX_PACKED).read_to_end(&mut d)?;
                out = Some(d);
            }
            Ok(false)
        })
        .map_err(other)?;
    out.ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// A CHD that holds one image (a DVD or UMD), not a CD's tracks.
struct Chd {
    chd: chd::Chd<BufReader<File>>,
    size: u64,
    pos: u64,
    /// The hunk in `buf`.
    held: Option<u32>,
    buf: Vec<u8>,
    scratch: Vec<u8>,
}

impl Chd {
    fn open(file: BufReader<File>) -> io::Result<Chd> {
        let mut chd = chd::Chd::open(file, None).map_err(other)?;
        let refs: Vec<_> = chd.metadata_refs().collect::<Result<_, _>>().map_err(other)?;
        for r in refs {
            let m = r.read(chd.inner()).map_err(other)?;
            if chd::metadata::KnownMetadata::is_cdrom(m.metatag) {
                return Err(io::ErrorKind::Unsupported.into());
            }
        }
        Ok(Chd {
            size: chd.header().logical_bytes(),
            buf: chd.get_hunksized_buffer(),
            chd,
            pos: 0,
            held: None,
            scratch: Vec::new(),
        })
    }
}

impl Read for Chd {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.size || self.buf.is_empty() {
            return Ok(0);
        }
        let hunk = self.buf.len() as u64;
        let (n, from) = ((self.pos / hunk) as u32, (self.pos % hunk) as usize);
        if self.held != Some(n) {
            self.held = None;
            self.chd
                .hunk(n)
                .and_then(|mut h| h.read_hunk_in(&mut self.scratch, &mut self.buf))
                .map_err(other)?;
            self.held = Some(n);
        }
        let take = b
            .len()
            .min(self.buf.len() - from)
            .min((self.size - self.pos) as usize);
        b[..take].copy_from_slice(&self.buf[from..from + take]);
        self.pos += take as u64;
        Ok(take)
    }
}

impl Forward for Chd {
    fn pass(&mut self, n: u64) -> io::Result<()> {
        self.pos = self.pos.saturating_add(n);
        Ok(())
    }
}
