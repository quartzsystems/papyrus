// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The contents of attachments, on disk: one file per attachment, named by its
//! id, in the attachments directory (`<data_dir>/attachments`).
//!
//! A file is a sequence of chunks, each a 4-byte big-endian length and a chunk
//! sealed with the attachment's own key ([`vault::DataKey::seal_chunk`]), at
//! most [`CHUNK`] bytes of the original each. The last chunk is sealed as the
//! last, so a file cut short or put together from other files does not open.
//! Uploads stream into `<id>.part` and become `<id>` only once whole.

use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use axum::body::{Body, Bytes};
use futures_util::{Stream, StreamExt, stream};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncWriteExt, BufReader, BufWriter},
};
use uuid::Uuid;

/// Plaintext bytes per chunk.
pub const CHUNK: usize = 1024 * 1024;

/// Partial uploads older than this are left over from a crash: removed.
const STALE_PART: Duration = Duration::from_secs(24 * 3600);

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the file is larger than {0} bytes")]
    TooLarge(u64),
    #[error("the upload was interrupted: {0}")]
    Body(axum::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("sealing failed")]
    Seal,
}

/// Where attachments' contents are kept.
#[derive(Debug, Clone)]
pub struct AttachmentStore {
    dir: PathBuf,
}

impl AttachmentStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, id: Uuid) -> PathBuf {
        self.dir.join(id.to_string())
    }

    fn part(&self, id: Uuid) -> PathBuf {
        self.dir.join(format!("{id}.part"))
    }

    /// Creates the directory if it is missing.
    pub async fn ensure(&self) -> io::Result<()> {
        tokio::fs::create_dir_all(&self.dir).await
    }

    /// Streams `body` into `<id>.part`, sealed with `key` for `id`, refusing
    /// more than `max` bytes. Returns the size of the original. On failure
    /// nothing is left behind.
    pub async fn write(
        &self,
        id: Uuid,
        key: &vault::DataKey,
        body: Body,
        max: u64,
    ) -> Result<u64, StoreError> {
        self.ensure().await?;
        let part = self.part(id);
        let result = write_sealed(&part, id, key, body, max).await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(&part).await;
        }
        result
    }

    /// Makes a written `<id>.part` the attachment's contents.
    pub async fn commit(&self, id: Uuid) -> io::Result<()> {
        tokio::fs::rename(self.part(id), self.path(id)).await
    }

    /// Removes an attachment's contents, whole or partial. Missing is fine.
    pub async fn remove(&self, id: Uuid) {
        for path in [self.part(id), self.path(id)] {
            match tokio::fs::remove_file(&path).await {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => tracing::warn!(path = %path.display(), error = %e,
                    "an attachment's file could not be removed"),
            }
        }
    }

    /// The original contents of attachment `id`, opened with `key` as they
    /// are read. A chunk that does not open ends the stream with an error.
    pub async fn read(
        &self,
        id: Uuid,
        key: vault::DataKey,
    ) -> io::Result<impl Stream<Item = io::Result<Bytes>> + Send + 'static> {
        let file = File::open(self.path(id)).await?;
        let reader = Reader {
            file: BufReader::new(file),
            owner: *id.as_bytes(),
            key,
            index: 0,
            next_len: None,
            done: false,
        };
        Ok(stream::unfold(reader, |mut r| async move {
            if r.done {
                return None;
            }
            match r.next_chunk().await {
                Ok(Some(chunk)) => Some((Ok(chunk), r)),
                Ok(None) => None,
                Err(e) => {
                    r.done = true;
                    Some((Err(e), r))
                }
            }
        })
        // Fused: the server may poll the body again once it has ended, and an
        // unfold panics if it is.
        .fuse())
    }

    /// The ids of the attachment files on disk, and removes partial uploads
    /// older than a day.
    pub async fn stored_ids(&self) -> io::Result<Vec<Uuid>> {
        let mut ids = Vec::new();
        let mut entries = match tokio::fs::read_dir(&self.dir).await {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(ids),
            Err(e) => return Err(e),
        };
        while let Some(entry) = entries.next_entry().await? {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if let Some(stem) = name.strip_suffix(".part") {
                let old = entry
                    .metadata()
                    .await
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| SystemTime::now().duration_since(t).ok())
                    .is_some_and(|age| age > STALE_PART);
                if old && stem.parse::<Uuid>().is_ok() {
                    let _ = tokio::fs::remove_file(entry.path()).await;
                }
                continue;
            }
            if let Ok(id) = name.parse::<Uuid>() {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    /// Removes files no attachment row names: left by an attachment whose
    /// row went away with its organization, or by a crash between the two.
    pub async fn sweep(&self, pool: &db::PgPool) -> Result<u64, db::Error> {
        let on_disk = self.stored_ids().await.map_err(|e| {
            db::Error::Corrupt(format!(
                "reading the attachments directory {}: {e}",
                self.dir.display()
            ))
        })?;
        let mut removed = 0;
        for batch in on_disk.chunks(1000) {
            let wanted = db::attachments::existing(pool, batch).await?;
            for id in batch.iter().filter(|id| !wanted.contains(id)) {
                self.remove(*id).await;
                removed += 1;
            }
        }
        Ok(removed)
    }
}

async fn write_sealed(
    path: &Path,
    id: Uuid,
    key: &vault::DataKey,
    body: Body,
    max: u64,
) -> Result<u64, StoreError> {
    let owner = id.as_bytes();
    let mut out = BufWriter::new(File::create(path).await?);
    let mut data = body.into_data_stream();
    let mut buf: Vec<u8> = Vec::with_capacity(CHUNK * 2);
    let mut index = 0u64;
    let mut size = 0u64;
    while let Some(next) = data.next().await {
        let bytes = next.map_err(StoreError::Body)?;
        size += bytes.len() as u64;
        if size > max {
            return Err(StoreError::TooLarge(max));
        }
        buf.extend_from_slice(&bytes);
        // A chunk is sealed once more follows it, so the last is known.
        while buf.len() > CHUNK {
            let sealed = key
                .seal_chunk(&buf[..CHUNK], owner, index, false)
                .map_err(|_| StoreError::Seal)?;
            write_chunk(&mut out, &sealed).await?;
            buf.drain(..CHUNK);
            index += 1;
        }
    }
    let sealed = key
        .seal_chunk(&buf, owner, index, true)
        .map_err(|_| StoreError::Seal)?;
    write_chunk(&mut out, &sealed).await?;
    out.flush().await?;
    out.into_inner().sync_all().await?;
    Ok(size)
}

async fn write_chunk(out: &mut BufWriter<File>, sealed: &[u8]) -> io::Result<()> {
    let len = u32::try_from(sealed.len()).map_err(|_| io::Error::other("chunk too large"))?;
    out.write_all(&len.to_be_bytes()).await?;
    out.write_all(sealed).await
}

struct Reader {
    file: BufReader<File>,
    owner: [u8; 16],
    key: vault::DataKey,
    index: u64,
    /// The length of the chunk about to be read, read ahead to know whether
    /// the one before it was the last.
    next_len: Option<u32>,
    done: bool,
}

impl Reader {
    /// The next length, or `None` at the end of the file.
    async fn read_len(&mut self) -> io::Result<Option<u32>> {
        let mut len = [0u8; 4];
        let mut got = 0;
        while got < 4 {
            let n = self.file.read(&mut len[got..]).await?;
            if n == 0 {
                return if got == 0 {
                    Ok(None)
                } else {
                    Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "truncated attachment",
                    ))
                };
            }
            got += n;
        }
        Ok(Some(u32::from_be_bytes(len)))
    }

    async fn next_chunk(&mut self) -> io::Result<Option<Bytes>> {
        let len = match self.next_len.take() {
            Some(len) => len,
            None if self.index == 0 => match self.read_len().await? {
                Some(len) => len,
                None => return Err(corrupt("the attachment file is empty")),
            },
            None => {
                self.done = true;
                return Ok(None);
            }
        };
        let len = usize::try_from(len).map_err(|_| corrupt("bad chunk length"))?;
        if len > CHUNK + vault::CHUNK_OVERHEAD {
            return Err(corrupt("bad chunk length"));
        }
        let mut sealed = vec![0u8; len];
        self.file.read_exact(&mut sealed).await?;
        self.next_len = self.read_len().await?;
        let last = self.next_len.is_none();
        let plain = self
            .key
            .open_chunk(&sealed, &self.owner, self.index, last)
            .map_err(|_| corrupt("an attachment chunk does not open"))?;
        self.index += 1;
        if last {
            self.done = true;
        }
        Ok(Some(Bytes::copy_from_slice(&plain)))
    }
}

fn corrupt(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn temp_store() -> AttachmentStore {
        AttachmentStore::new(std::env::temp_dir().join(format!("papyrus-test-{}", Uuid::now_v7())))
    }

    async fn round_trip(store: &AttachmentStore, data: Vec<u8>) -> Vec<u8> {
        let key = vault::DataKey::generate().unwrap();
        let id = Uuid::now_v7();
        let size = store
            .write(id, &key, Body::from(data.clone()), u64::MAX)
            .await
            .unwrap();
        assert_eq!(size, data.len() as u64);
        store.commit(id).await.unwrap();
        let back = read_all(store, id, key).await.unwrap();
        store.remove(id).await;
        back
    }

    #[tokio::test]
    async fn a_read_file_stays_ended_when_polled_again() {
        let store = temp_store();
        let key = vault::DataKey::generate().unwrap();
        let id = Uuid::now_v7();
        store
            .write(id, &key, Body::from(b"hello".to_vec()), u64::MAX)
            .await
            .unwrap();
        store.commit(id).await.unwrap();
        let mut s = Box::pin(store.read(id, key).await.unwrap());
        assert_eq!(
            s.next().await.unwrap().unwrap(),
            Bytes::from_static(b"hello")
        );
        assert!(s.next().await.is_none());
        assert!(s.next().await.is_none());
        let _ = std::fs::remove_dir_all(store.dir());
    }

    async fn read_all(
        store: &AttachmentStore,
        id: Uuid,
        key: vault::DataKey,
    ) -> io::Result<Vec<u8>> {
        let mut s = Box::pin(store.read(id, key).await?);
        let mut out = Vec::new();
        while let Some(chunk) = s.next().await {
            out.extend_from_slice(&chunk?);
        }
        Ok(out)
    }

    #[tokio::test]
    async fn files_of_every_size_come_back_whole() {
        let store = temp_store();
        for len in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK + 7] {
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            assert_eq!(round_trip(&store, data.clone()).await, data, "{len} bytes");
        }
        let _ = tokio::fs::remove_dir_all(store.dir()).await;
    }

    #[tokio::test]
    async fn too_large_leaves_nothing() {
        let store = temp_store();
        let key = vault::DataKey::generate().unwrap();
        let id = Uuid::now_v7();
        let err = store
            .write(id, &key, Body::from(vec![0u8; 100]), 99)
            .await
            .unwrap_err();
        assert!(matches!(err, StoreError::TooLarge(99)));
        assert!(store.stored_ids().await.unwrap().is_empty());
        assert!(!store.part(id).exists());
        let _ = tokio::fs::remove_dir_all(store.dir()).await;
    }

    #[tokio::test]
    async fn cut_or_rekeyed_files_do_not_open() {
        let store = temp_store();
        let key = vault::DataKey::generate().unwrap();
        let id = Uuid::now_v7();
        let data = vec![7u8; CHUNK + 10];
        store
            .write(id, &key, Body::from(data), u64::MAX)
            .await
            .unwrap();
        store.commit(id).await.unwrap();
        let other = vault::DataKey::generate().unwrap();
        assert!(read_all(&store, id, other).await.is_err());

        // Without its last chunk, the first is not sealed as the last.
        let bytes = tokio::fs::read(store.path(id)).await.unwrap();
        let first = 4 + CHUNK + vault::CHUNK_OVERHEAD;
        tokio::fs::write(store.path(id), &bytes[..first])
            .await
            .unwrap();
        assert!(read_all(&store, id, key).await.is_err());
        let _ = tokio::fs::remove_dir_all(store.dir()).await;
    }
}
