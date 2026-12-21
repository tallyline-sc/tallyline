// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filesystem adapter results.

pub use crate::backup::BackupCandidate;
pub use crate::config::{LoadedSettings, SettingsIssue};
pub use crate::folder_scanner::FolderScanIssue;
pub use crate::folder_scanner::preview::{FolderPreview, PreviewIssues};
pub use crate::layout::{DirectoryIssue, DirectoryIssueKind};
pub use crate::manual_panels::{PanelFileError, PanelSourceError};
pub use crate::stable_file::batch::{BatchStatus, ImportBatch, ImportCounts};
pub use crate::stable_file::folder::FolderIntake;
pub use crate::stable_file::import::{CommitDecision, FolderAdmission, FolderOutcome};
pub use crate::stable_file::model::{
    FileFingerprint, FileIntake, FileRefusal, InvalidQuietPeriod, StableFileSettings,
};
pub use crate::stable_file::register::{FileReservation, FileStatus};
pub use crate::template_sources::TemplateReadError;
pub use crate::working_copies::CropCheck;
pub use tallyline_capture::api::model::{FolderDepth, FolderSelection};

/// The RGBA pixels of immutable bundled legal artwork.
pub struct LogoRaster {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Unpremultiplied red, green, blue and alpha bytes in row order.
    pub rgba: Vec<u8>,
}
pub use crate::game_config::LoadedGamePreferences;

/// Exact configuration input for a coordinated migration backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigBackupSource {
    /// Validated supported schema of these bytes.
    pub schema: u32,
    /// Original bytes, retained without reserialisation.
    pub bytes: Vec<u8>,
}
pub use crate::image_intake::model::{
    DecodedImage, Downscaled, Encoding, HdrContainer, ImageFormat, ImageIntake,
    ImageIntakeSettings, InvalidImageIntakeSettings, SetAsideReason,
};
pub use crate::manual_attachment::{
    AttachmentEncodingSettings, AttachmentImageError, AttachmentPreview, EncodedAttachment,
};

pub use crate::png_output::PngOutputError;
pub use crate::private_artifact::PrivateArtifactError;
