//! The loopback server's opt-in private slot for an unfinished draft.
//! Browser requests cannot choose paths or supply or receive checkpoint bytes.

use super::{card_catalog, web_draft_pool, DraftWeb, Session};
use crate::draft::{restore_draft_checkpoint, save_draft_checkpoint, Direction};
use crate::draft_ai::DraftAiKind;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const FORMAT: &str = "agricola-private-web-draft";
const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedDraft {
    format: String,
    version: u32,
    pool_kind: String,
    draft_ai: DraftAiKind,
    card_set_hash: String,
    checkpoint: String,
    content_hash: String,
}

impl SavedDraft {
    /// Detect accidental changes to Web settings as well as the core replay.
    /// This is not authentication: the file remains private operator data.
    fn computed_hash(&self) -> Result<String, serde_json::Error> {
        let content = serde_json::to_vec(&(
            &self.format,
            self.version,
            &self.pool_kind,
            self.draft_ai,
            &self.card_set_hash,
            &self.checkpoint,
        ))?;
        Ok(format!("{:x}", Sha256::digest(content)))
    }
}

pub(super) struct DraftCheckpointStore {
    #[cfg(target_os = "linux")]
    directory: private_file::Directory,
}

impl DraftCheckpointStore {
    pub(super) fn from_environment() -> Option<Self> {
        let configured = std::env::var_os("AGRICOLA_WEB_DRAFT_CHECKPOINT_DIR")?;
        #[cfg(target_os = "linux")]
        if let Ok(directory) = private_file::Directory::open(configured.as_ref()) {
            return Some(Self { directory });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = configured;
        // Do not expose an actual path or OS error even in startup output.
        eprintln!("Web draft checkpoints are disabled: a private Linux directory is required.");
        None
    }

    pub(super) fn save(&self, session: &Session) -> Result<(), String> {
        let draft = session
            .draft
            .as_ref()
            .filter(|draft| !draft.game_started && !draft.state.is_complete())
            .ok_or("途中保存できるドラフトがありません。")?;
        let error = "ドラフトを保存できません。前の保存は変更されていません。";
        let checkpoint = save_draft_checkpoint(&draft.setup, &draft.state).map_err(|_| error)?;
        let mut saved = SavedDraft {
            format: FORMAT.into(),
            version: VERSION,
            pool_kind: draft.pool_kind.clone(),
            draft_ai: draft.draft_ai,
            card_set_hash: draft.card_set.content_hash(),
            checkpoint,
            content_hash: String::new(),
        };
        saved.content_hash = saved.computed_hash().map_err(|_| error)?;
        let bytes = serde_json::to_vec(&saved).map_err(|_| error)?;
        self.write(&bytes).map_err(|_| error.to_owned())
    }

    pub(super) fn restore(&self, session: &mut Session) -> Result<(), String> {
        if !session.can_restore_draft() {
            return Err("現在の対戦またはドラフトを終了してから再開してください。".into());
        }
        let data = match self.read() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err("途中保存されたドラフトがありません。".into());
            }
            Err(_) => return Err("途中保存を安全に読み込めません。".into()),
            Ok(data) => data,
        };
        let error = "途中保存が破損しているか、このバージョンでは再開できません。";
        let saved: SavedDraft = serde_json::from_slice(&data).map_err(|_| error)?;
        if saved.format != FORMAT
            || saved.version != VERSION
            || saved.computed_hash().map_err(|_| error)? != saved.content_hash
        {
            return Err(error.into());
        }
        let (setup, state) = restore_draft_checkpoint(&saved.checkpoint).map_err(|_| error)?;
        let (card_set, pool, deck_version, ruleset_id) =
            web_draft_pool(&saved.pool_kind, setup.mode, setup.player_count).map_err(|_| error)?;
        if state.is_complete()
            || setup.pool != pool
            || setup.deck_version != deck_version
            || setup.ruleset.id != ruleset_id
            || setup.ruleset.direction_occupation != Direction::Right
            || setup.ruleset.direction_minor != Direction::Right
            || setup.ruleset.decision_time_limit_ms.is_some()
            || saved.card_set_hash != card_set.content_hash()
        {
            return Err(error.into());
        }
        // Commit only the validated draft. Keep the current Game, log, and CPU
        // settings unchanged; the next player action is still required.
        session.draft = Some(DraftWeb {
            setup,
            state,
            catalog: card_catalog(&card_set),
            card_set,
            pool_kind: saved.pool_kind,
            game_started: false,
            draft_ai: saved.draft_ai,
        });
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn write(&self, data: &[u8]) -> std::io::Result<()> {
        self.directory.write(data)
    }

    #[cfg(not(target_os = "linux"))]
    fn write(&self, _data: &[u8]) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    #[cfg(target_os = "linux")]
    fn read(&self) -> std::io::Result<Vec<u8>> {
        self.directory.read()
    }

    #[cfg(not(target_os = "linux"))]
    fn read(&self) -> std::io::Result<Vec<u8>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

// Linux only: use an opened directory and procfs to keep every operation in
// that same directory even if its original path is renamed. Only the server
// operator can configure it. Other platforms are deliberately disabled.
#[cfg(target_os = "linux")]
mod private_file {
    use std::fs::{self, File, Metadata, OpenOptions};
    use std::io::{self, Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::path::{Path, PathBuf};

    const FILE_NAME: &str = "draft-checkpoint.json";
    const MAX_BYTES: u64 = 128 * 1024;

    pub(super) struct Directory {
        directory: File,
        anchor: PathBuf,
    }

    impl Directory {
        pub(super) fn open(root: &Path) -> io::Result<Self> {
            if !root.is_absolute() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let original = fs::symlink_metadata(root)?;
            if !original.is_dir() || !private(&original) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            let directory = File::open(root)?;
            let anchor = PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()));
            let meta = directory.metadata()?;
            if !meta.is_dir()
                || !private(&meta)
                || !same_inode(&original, &meta)
                || !same_inode(&fs::metadata(&anchor)?, &meta)
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(Self { directory, anchor })
        }

        fn slot(&self) -> io::Result<PathBuf> {
            if !private(&self.directory.metadata()?) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(self.anchor.join(FILE_NAME))
        }

        pub(super) fn read(&self) -> io::Result<Vec<u8>> {
            let path = self.slot()?;
            let original = fs::symlink_metadata(&path)?;
            if !original.is_file() || !private(&original) || original.len() > MAX_BYTES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let file = File::open(path)?;
            let meta = file.metadata()?;
            if !meta.is_file() || !private(&meta) || !same_inode(&original, &meta) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut data = Vec::new();
            file.take(MAX_BYTES + 1).read_to_end(&mut data)?;
            if data.len() as u64 > MAX_BYTES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(data)
        }

        pub(super) fn write(&self, data: &[u8]) -> io::Result<()> {
            if data.len() as u64 > MAX_BYTES {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let slot = self.slot()?;
            let temp = self
                .anchor
                .join(format!(".draft-{:016x}.tmp", rand::random::<u64>()));
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temp)?;
            let result = (|| {
                // A restrictive process umask must not replace a readable
                // save with a file that cannot be reopened after restart.
                if file.metadata()?.mode() & 0o777 != 0o600 {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                file.write_all(data)?;
                file.sync_all()?;
                // Replace only after the complete new file has been written.
                // Both paths are held in the same configured directory.
                fs::rename(&temp, &slot)
            })();
            if result.is_err() {
                let _ = fs::remove_file(&temp);
            }
            result
        }
    }

    fn private(meta: &Metadata) -> bool {
        meta.mode() & 0o077 == 0
    }

    fn same_inode(a: &Metadata, b: &Metadata) -> bool {
        a.dev() == b.dev() && a.ino() == b.ino()
    }
}
