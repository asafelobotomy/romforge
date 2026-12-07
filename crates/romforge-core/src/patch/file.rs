use std::path::Path;

use super::{Kind, apply, info, ppf_records};

/// Apply a patch to the file `source`, writing `out` (which must not
/// exist), without holding a disc image in memory: a PPF is copied then
/// changed in place, an xdelta decoded window by window reading the source
/// where it points. The others (cartridge formats) go through [`apply`].
/// On failure nothing is left at `out`.
pub fn apply_file(patch: &[u8], source: &Path, out: &Path) -> Result<(), crate::Error> {
    let mut made = false;
    let r = write(patch, source, out, &mut made);
    if r.is_err() && made {
        let _ = std::fs::remove_file(out);
    }
    r
}

/// [`apply_file`]; `made` says whether `out` was created.
fn write(patch: &[u8], source: &Path, out: &Path, made: &mut bool) -> Result<(), crate::Error> {
    use std::io::{Seek, SeekFrom, Write};
    let bad = |m: &str| crate::Error::Dat(format!("patch: {m}"));
    let create = |made: &mut bool| -> std::io::Result<std::fs::File> {
        let f = std::fs::File::create_new(out)?;
        *made = true;
        Ok(f)
    };
    let i = info(patch).ok_or_else(|| bad("not a patch romforge reads"))?;
    match i.kind {
        Kind::Ppf => {
            let ppf = ppf_records(patch).ok_or_else(|| bad("a damaged PPF"))?;
            let mut f = std::fs::File::open(source)?;
            if let Some((at, block)) = ppf.check {
                let mut have = vec![0u8; block.len()];
                f.seek(SeekFrom::Start(at))?;
                if std::io::Read::read_exact(&mut f, &mut have).is_err() || have != block {
                    return Err(bad(
                        "this PPF was made for another image (its check block differs)",
                    ));
                }
            }
            if ppf
                .size
                .is_some_and(|s| s != f.metadata().map(|m| m.len()).unwrap_or(0))
            {
                return Err(bad("this PPF was made for an image of another size"));
            }
            // A record may grow the image a little (as in memory), never
            // far: a hostile PPF3 offset would make a file of any size.
            let limit = f.metadata()?.len().saturating_add(super::MAX_SIZE);
            if ppf
                .records
                .iter()
                .any(|(at, data)| at.checked_add(data.len() as u64).is_none_or(|end| end > limit))
            {
                return Err(bad("this PPF writes far past the end of the image"));
            }
            drop(f);
            let mut w = create(made)?;
            std::io::copy(&mut std::fs::File::open(source)?, &mut w)?;
            for (at, data) in &ppf.records {
                w.seek(SeekFrom::Start(*at))?;
                w.write_all(data)?;
            }
            w.sync_all()?;
            Ok(())
        }
        Kind::Xdelta => {
            let len = std::fs::metadata(source)?.len();
            let mut src = FileSource(std::fs::File::open(source)?, len);
            let plain = crate::vcdiff::plain(patch).map_err(|e| bad(&format!("xdelta: {e}")))?;
            // The target's size is the patch's to say, so it is capped: twice
            // the image, and never under 1 GiB.
            let cap = len.saturating_mul(2).max(1 << 30);
            let mut w = Capped(std::io::BufWriter::new(create(made)?), cap);
            oxidelta::compress::DeltaDecoder::new(&plain[..])
                .decode_to(&mut src, &mut w)
                .map_err(|e| bad(&format!("xdelta: {e}")))?;
            w.0.into_inner().map_err(|e| e.into_error())?.sync_all()?;
            Ok(())
        }
        _ => {
            // Checked before it is read: a disc image is never held whole.
            if std::fs::metadata(source)?.len() > super::MAX_SIZE {
                return Err(bad("IPS, BPS and UPS patches apply to files of at most 64 MiB"));
            }
            let data = std::fs::read(source)?;
            let patched = apply(patch, &data).ok_or_else(|| bad("it doesn't fit this file"))?;
            let mut w = create(made)?;
            w.write_all(&patched)?;
            w.sync_all()?;
            Ok(())
        }
    }
}

/// What [`apply_file`] would write, as its SHA1 and size, without writing
/// it: a disc image patched in passing, for naming a patched dump. A PPF
/// that writes past the image's end isn't followed (`None`), nor is a
/// patch that doesn't fit.
pub fn patched_sha1(patch: &[u8], source: &Path) -> Result<Option<(String, u64)>, crate::Error> {
    use std::io::Read;
    let i = info(patch).ok_or_else(|| crate::Error::Dat("patch: not a patch romforge reads".into()))?;
    let len = std::fs::metadata(source)?.len();
    let mut out = Hashing(sha1::Sha1::default(), 0);
    match i.kind {
        Kind::Ppf => {
            let Some(ppf) = ppf_records(patch) else {
                return Ok(None);
            };
            if ppf.size.is_some_and(|s| s != len)
                || ppf
                    .records
                    .iter()
                    .any(|(at, d)| at.checked_add(d.len() as u64).is_none_or(|end| end > len))
            {
                return Ok(None);
            }
            let mut f = std::io::BufReader::new(std::fs::File::open(source)?);
            let mut chunk = vec![0u8; 1 << 20];
            let mut start = 0u64;
            while start < len {
                let n = (len - start).min(chunk.len() as u64) as usize;
                f.read_exact(&mut chunk[..n])?;
                let end = start + n as u64;
                if let Some((at, block)) = ppf.check
                    && at < end
                    && at + block.len() as u64 > start
                {
                    let from = at.max(start);
                    let to = (at + block.len() as u64).min(end);
                    if chunk[(from - start) as usize..(to - start) as usize]
                        != block[(from - at) as usize..(to - at) as usize]
                    {
                        return Ok(None);
                    }
                }
                for (at, data) in &ppf.records {
                    let r_end = at + data.len() as u64;
                    if *at < end && r_end > start {
                        let from = (*at).max(start);
                        let to = r_end.min(end);
                        chunk[(from - start) as usize..(to - start) as usize]
                            .copy_from_slice(&data[(from - at) as usize..(to - at) as usize]);
                    }
                }
                std::io::Write::write_all(&mut out, &chunk[..n])?;
                start = end;
            }
        }
        Kind::Xdelta => {
            let mut src = FileSource(std::fs::File::open(source)?, len);
            let Ok(plain) = crate::vcdiff::plain(patch) else {
                return Ok(None);
            };
            let mut w = Capped(&mut out, len.saturating_mul(2).max(1 << 30));
            if oxidelta::compress::DeltaDecoder::new(&plain[..])
                .decode_to(&mut src, &mut w)
                .is_err()
            {
                return Ok(None);
            }
        }
        _ => {
            if len > super::MAX_SIZE {
                return Ok(None);
            }
            let Some(patched) = apply(patch, &std::fs::read(source)?) else {
                return Ok(None);
            };
            std::io::Write::write_all(&mut out, &patched)?;
        }
    }
    Ok(Some((crate::hash::hex(&sha1::Digest::finalize(out.0)), out.1)))
}

/// A writer that only hashes, counting the bytes.
struct Hashing(sha1::Sha1, u64);

impl std::io::Write for Hashing {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        sha1::Digest::update(&mut self.0, buf);
        self.1 += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// An xdelta's source, read from a file where the patch points.
struct FileSource(std::fs::File, u64);

impl oxidelta::vcdiff::decoder::SourceProvider for FileSource {
    fn read_source(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, oxidelta::vcdiff::DecodeError> {
        use std::io::{Read, Seek, SeekFrom};
        let io = oxidelta::vcdiff::DecodeError::Io;
        self.0.seek(SeekFrom::Start(offset)).map_err(io)?;
        let mut n = 0;
        while n < buf.len() {
            match self.0.read(&mut buf[n..]).map_err(io)? {
                0 => break,
                k => n += k,
            }
        }
        Ok(n)
    }

    fn source_len(&self) -> Option<u64> {
        Some(self.1)
    }
}

/// A writer that refuses to go past its byte budget.
pub(super) struct Capped<W>(pub(super) W, pub(super) u64);

impl<W: std::io::Write> std::io::Write for Capped<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if buf.len() as u64 > self.1 {
            return Err(std::io::Error::other("the patched file would be too big"));
        }
        let n = self.0.write(buf)?;
        self.1 -= n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}
