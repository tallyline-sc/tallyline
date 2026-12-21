// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder assignment at the capture time.

use crate::capture_time::CaptureTime;
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{
    CaptureInstant, EnvironmentMapping, GameEnvironment, VersionAtCapture,
};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp, UexEnvironment};

/// User preference for one configured folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvironmentChoice {
    /// Use the channel encoded in the screenshot directory.
    #[default]
    Automatic,
    /// Use the configured game channel for the whole folder.
    Fixed(GameEnvironment),
    /// Require an explicit selection on every image.
    AskEveryImage,
}

/// Channel evidence available at import without retaining a path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FolderEvidence {
    /// Configured selection policy for this directory.
    pub choice: EnvironmentChoice,
    /// Channel identified from the configured screenshot directory.
    pub from_path: Option<GameEnvironment>,
    /// Known running channel at this image's capture time, when available.
    pub observed_at_capture: Option<GameEnvironment>,
}

/// Origin of the selected game channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvironmentSource {
    /// Recognised screenshot directory.
    Path,
    /// Channel configured for the whole directory.
    Fixed,
    /// Explicit choice for this image.
    User,
}

/// Reason why an image needs an explicit channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PendingReason {
    /// The folder has no recognised channel.
    UnknownFolder,
    /// Folder preferences require selection for every image.
    AskEveryImage,
    /// Folder and observed channel map to different UEX environments.
    Conflict {
        /// Channel selected by the folder policy.
        folder: GameEnvironment,
        /// Running channel offered only as a suggestion.
        observed: GameEnvironment,
    },
}

/// The channel decision held independently of later mapping and history changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrozenAssignment {
    /// A channel with its original UEX mapping.
    Bound {
        /// Selected Star Citizen channel.
        channel: GameEnvironment,
        /// UEX environment bound when the channel was selected.
        environment: UexEnvironment,
        /// How the channel was selected.
        source: EnvironmentSource,
    },
    /// The image still needs an explicit channel choice.
    Pending(PendingReason),
}

/// The next state for one imported image.
#[derive(Debug)]
pub enum FolderAssignment<'history> {
    /// Waiting for the first successful version observation.
    Imported(ImportedCapture),
    /// Waiting for an explicit choice in the capture queue.
    EnvironmentPending(PendingEnvironment),
    /// The environment is resolved and version evidence is available.
    Ready(ReadyCapture<'history>),
}

#[derive(Clone, Copy, Debug)]
struct Target {
    channel: GameEnvironment,
    environment: UexEnvironment,
    source: EnvironmentSource,
}

impl Target {
    fn new(
        channel: GameEnvironment,
        source: EnvironmentSource,
        mapping: &EnvironmentMapping,
    ) -> Self {
        Self {
            channel,
            environment: mapping.environment(channel),
            source,
        }
    }
}

/// Stable image identity with its attributed capture time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureOrigin {
    /// Content hash of the admitted image.
    pub id: CaptureId,
    /// Capture instant including its source and certainty.
    pub time: CaptureTime,
}

impl CaptureOrigin {
    fn ready<'history>(
        self,
        target: Target,
        history: &'history GameVersionHistory,
    ) -> Option<ReadyCapture<'history>> {
        let version = history.at_capture(target.environment, self.time.instant())?;
        Some(ReadyCapture {
            image: self,
            target,
            version,
        })
    }
}

impl FrozenAssignment {
    const fn from_target(decision: Result<Target, PendingReason>) -> Self {
        match decision {
            Ok(target) => Self::Bound {
                channel: target.channel,
                environment: target.environment,
                source: target.source,
            },
            Err(reason) => Self::Pending(reason),
        }
    }
}

impl FolderEvidence {
    /// Evaluates the current evidence and mapping without admitting an image.
    #[must_use]
    pub fn preview(self, mapping: &EnvironmentMapping) -> FrozenAssignment {
        FrozenAssignment::from_target(self.target(mapping))
    }

    fn target(self, mapping: &EnvironmentMapping) -> Result<Target, PendingReason> {
        let (channel, source) = match self.choice {
            EnvironmentChoice::Automatic => (
                self.from_path.ok_or(PendingReason::UnknownFolder)?,
                EnvironmentSource::Path,
            ),
            EnvironmentChoice::Fixed(channel) => (channel, EnvironmentSource::Fixed),
            EnvironmentChoice::AskEveryImage => return Err(PendingReason::AskEveryImage),
        };
        let target = Target::new(channel, source, mapping);
        if let Some(observed) = self.observed_at_capture
            && mapping.environment(observed) != target.environment
        {
            return Err(PendingReason::Conflict {
                folder: channel,
                observed,
            });
        }
        Ok(target)
    }
}

/// An image with the folder decision frozen at import.
#[derive(Clone, Copy, Debug)]
pub struct ImportedCapture {
    image: CaptureOrigin,
    decision: Result<Target, PendingReason>,
}

impl ImportedCapture {
    /// Restores the original decision, rejecting conflicts that name the same channel twice.
    #[must_use]
    pub fn reconstitute(origin: CaptureOrigin, decision: FrozenAssignment) -> Option<Self> {
        let decision = match decision {
            FrozenAssignment::Bound {
                channel,
                environment,
                source,
            } => Ok(Target {
                channel,
                environment,
                source,
            }),
            FrozenAssignment::Pending(PendingReason::Conflict { folder, observed })
                if folder == observed =>
            {
                return None;
            }
            FrozenAssignment::Pending(reason) => Err(reason),
        };
        Some(Self {
            image: origin,
            decision,
        })
    }

    /// Returns the stored decision without resolving the image against game version history.
    #[must_use]
    pub const fn assignment(&self) -> FrozenAssignment {
        FrozenAssignment::from_target(self.decision)
    }

    /// Applies the folder settings and channel mapping once.
    #[must_use]
    pub fn from_folder(
        image: CaptureOrigin,
        evidence: FolderEvidence,
        mapping: &EnvironmentMapping,
    ) -> Self {
        let decision = evidence.target(mapping);
        Self { image, decision }
    }

    /// Confirms an uncertain time at or before the displayed instant for a bound channel.
    #[must_use]
    pub fn confirm_time(mut self, at: Timestamp) -> Option<Self> {
        if self.decision.is_err()
            || !matches!(self.image.time.instant(), CaptureInstant::Uncertain(_))
        {
            return None;
        }
        self.image.time = self.image.time.confirm(at)?;
        Some(self)
    }

    /// Returns the image identity and its attributed capture time.
    #[must_use]
    pub const fn origin(&self) -> CaptureOrigin {
        self.image
    }

    /// Classifies the image against observations at its attributed capture time.
    #[must_use]
    pub fn resolve(self, history: &GameVersionHistory) -> FolderAssignment<'_> {
        match self.decision {
            Err(reason) if history.has_observations() => {
                FolderAssignment::EnvironmentPending(PendingEnvironment {
                    image: self.image,
                    reason,
                })
            }
            Err(_) => FolderAssignment::Imported(self),
            Ok(target) => match self.image.ready(target, history) {
                Some(ready) => FolderAssignment::Ready(ready),
                None => FolderAssignment::Imported(self),
            },
        }
    }
}

/// An image awaiting one explicit channel selection.
#[derive(Debug)]
pub struct PendingEnvironment {
    image: CaptureOrigin,
    reason: PendingReason,
}

impl PendingEnvironment {
    /// Returns the image identity and original capture time.
    #[must_use]
    pub const fn origin(&self) -> CaptureOrigin {
        self.image
    }

    /// Returns the reason shown in the queue.
    #[must_use]
    pub const fn reason(&self) -> PendingReason {
        self.reason
    }

    /// Freezes this image's explicit channel and its mapped UEX environment.
    #[must_use]
    pub fn choose(
        &self,
        channel: GameEnvironment,
        mapping: &EnvironmentMapping,
    ) -> ImportedCapture {
        ImportedCapture {
            image: self.image,
            decision: Ok(Target::new(channel, EnvironmentSource::User, mapping)),
        }
    }

    /// Binds the user's choice and classifies the original capture instant.
    ///
    /// # Errors
    /// Returns the pending image unchanged if the supplied history is empty.
    pub fn assign_environment<'history>(
        self,
        channel: GameEnvironment,
        mapping: &EnvironmentMapping,
        history: &'history GameVersionHistory,
    ) -> Result<ReadyCapture<'history>, Self> {
        match self.choose(channel, mapping).resolve(history) {
            FolderAssignment::Ready(ready) => Ok(ready),
            FolderAssignment::Imported(_) | FolderAssignment::EnvironmentPending(_) => Err(self),
        }
    }
}

/// A resolved image with its version evidence for recognition.
#[derive(Debug)]
pub struct ReadyCapture<'history> {
    image: CaptureOrigin,
    target: Target,
    version: VersionAtCapture<'history>,
}

impl<'history> ReadyCapture<'history> {
    /// Returns the image identity and its attributed capture time.
    #[must_use]
    pub const fn origin(&self) -> CaptureOrigin {
        self.image
    }

    /// Returns how the game channel was selected.
    #[must_use]
    pub const fn source(&self) -> EnvironmentSource {
        self.target.source
    }

    /// Returns the selected Star Citizen channel.
    #[must_use]
    pub const fn channel(&self) -> GameEnvironment {
        self.target.channel
    }

    /// Returns the UEX environment bound to the selected channel.
    #[must_use]
    pub const fn environment(&self) -> UexEnvironment {
        self.target.environment
    }

    /// Returns the history classification without deciding any patch ambiguity.
    #[must_use]
    pub const fn version(&self) -> VersionAtCapture<'history> {
        self.version
    }
}
