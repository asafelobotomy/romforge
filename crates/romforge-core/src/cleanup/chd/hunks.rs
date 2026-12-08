//! A CHD written with its hunks compressed on several threads: whole hunks
//! are gathered a batch at a time, compressed side by side, then stored in
//! order.

use std::io::{self, Seek, Write};

use chd::write::{ChdWriter, HunkCompressor};

pub(super) struct Hunks<W: Write + Seek> {
    writer: ChdWriter<W>,
    compressors: Vec<HunkCompressor>,
    hunk: usize,
    batch: Vec<u8>,
}

impl<W: Write + Seek> Hunks<W> {
    pub(super) fn new(writer: ChdWriter<W>, hunk: u32) -> chd::Result<Self> {
        let threads = crate::parallel::threads(0);
        let compressors = (0..threads)
            .map(|_| writer.compressor())
            .collect::<chd::Result<_>>()?;
        Ok(Hunks {
            writer,
            compressors,
            hunk: hunk as usize,
            batch: Vec::new(),
        })
    }

    fn batch_bytes(&self) -> usize {
        self.compressors.len() * self.hunk
    }

    /// Store the whole hunks gathered so far.
    fn store(&mut self) -> chd::Result<()> {
        let whole = self.batch.len() - self.batch.len() % self.hunk;
        let Hunks {
            writer,
            compressors,
            hunk,
            batch,
        } = self;
        std::thread::scope(|s| -> chd::Result<()> {
            let jobs: Vec<_> = batch[..whole]
                .chunks_exact(*hunk)
                .zip(compressors.iter_mut())
                .map(|(h, c)| s.spawn(move || c.compress(h)))
                .collect();
            for job in jobs {
                let compressed = job.join().map_err(|_| chd::Error::CompressionError)??;
                writer.write_compressed_hunk(compressed)?;
            }
            Ok(())
        })?;
        self.batch.drain(..whole);
        Ok(())
    }

    /// Store what is left (a last part-hunk the writer pads): the writer,
    /// with all the data, for its metadata and `finish`.
    pub(super) fn into_writer(mut self) -> chd::Result<ChdWriter<W>> {
        self.store()?;
        self.writer.write_all(&self.batch)?;
        Ok(self.writer)
    }
}

impl<W: Write + Seek> Write for Hunks<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = buf.len().min(self.batch_bytes() - self.batch.len());
        self.batch.extend_from_slice(&buf[..n]);
        if self.batch.len() == self.batch_bytes() {
            self.store().map_err(io::Error::other)?;
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
