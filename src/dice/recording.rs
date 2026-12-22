//! A throw's recording: each die's pose on every physics step, so the throw replays the
//! same way on any machine, and its bytes for online play.

use std::fmt;

use nalgebra::{Quaternion, UnitQuaternion};
use nalgebra_glm::Vec3;

use crate::online::Recording;
use crate::rules::Dice;

use super::faces::up_face;

/// Marks the bytes of a dice recording.
const MAGIC: &[u8; 4] = b"DICE";
/// The layout version of the bytes.
const VERSION: u32 = 1;
const HEADER_BYTES: usize = 12;
/// Seven floats per die (position, then rotation as i, j, k, w), two dice per frame.
const FRAME_BYTES: usize = 2 * 7 * 4;

/// Where a die is and how it is turned, in the tray's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiePose {
    pub position: Vec3,
    pub rotation: UnitQuaternion<f32>,
}

/// Both dice's poses on one physics step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiceFrame {
    pub first: DiePose,
    pub second: DiePose,
}

/// Every physics step of one throw, first to last; the last frame is where the dice rest.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DiceRecording {
    frames: Vec<DiceFrame>,
}

/// Why bytes are not a dice recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingError {
    /// The bytes do not start with the recording's marker and version.
    NotARecording,
    /// The bytes end before the frames they announce.
    Truncated { expected: usize, found: usize },
}

impl fmt::Display for RecordingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotARecording => write!(f, "the bytes are not a dice recording"),
            Self::Truncated { expected, found } => {
                write!(f, "a dice recording of {expected} bytes holds {found}")
            }
        }
    }
}

impl std::error::Error for RecordingError {}

impl DiePose {
    /// The pose `share` of the way from this one to `next`.
    fn towards(&self, next: &Self, share: f32) -> Self {
        let turned = self
            .rotation
            .try_slerp(&next.rotation, share, f32::EPSILON)
            .unwrap_or(next.rotation);
        Self {
            position: self.position.lerp(&next.position, share),
            rotation: turned,
        }
    }
}

impl DiceFrame {
    fn towards(&self, next: &Self, share: f32) -> Self {
        Self {
            first: self.first.towards(&next.first, share),
            second: self.second.towards(&next.second, share),
        }
    }
}

impl DiceRecording {
    /// The number of physics steps per second the recording was made at.
    pub const STEPS_PER_SECOND: f32 = 60.0;

    pub fn frames(&self) -> &[DiceFrame] {
        &self.frames
    }

    pub(super) fn push(&mut self, frame: DiceFrame) {
        self.frames.push(frame);
    }

    /// How long the recording plays, in seconds.
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 / Self::STEPS_PER_SECOND
    }

    /// The frame shown `seconds` into playback, holding the last frame once it ends. Between
    /// two physics steps the dice are part of the way from one to the next: a screen never
    /// draws in time with the steps, and whole steps would show some twice and skip others.
    pub fn frame_at(&self, seconds: f32) -> Option<DiceFrame> {
        let steps = seconds.max(0.0) * Self::STEPS_PER_SECOND;
        let index = steps as usize;
        match (self.frames.get(index), self.frames.get(index + 1)) {
            (Some(frame), Some(next)) => Some(frame.towards(next, steps.fract())),
            _ => self.frames.last().copied(),
        }
    }

    /// The faces pointing most nearly up in the last frame: what a replay ends on.
    pub fn final_faces(&self) -> Option<Dice> {
        let last = self.frames.last()?;
        Some(Dice {
            first: up_face(&last.first.rotation).face,
            second: up_face(&last.second.rotation).face,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER_BYTES + self.frames.len() * FRAME_BYTES);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&(self.frames.len() as u32).to_le_bytes());
        for frame in &self.frames {
            write_pose(&mut bytes, &frame.first);
            write_pose(&mut bytes, &frame.second);
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, RecordingError> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(4) != Some(MAGIC.as_slice()) || reader.u32() != Some(VERSION) {
            return Err(RecordingError::NotARecording);
        }
        let count = reader.u32().ok_or(RecordingError::NotARecording)? as usize;
        let expected = HEADER_BYTES + count * FRAME_BYTES;
        if bytes.len() != expected {
            return Err(RecordingError::Truncated {
                expected,
                found: bytes.len(),
            });
        }
        let frames = (0..count)
            .map(|_| DiceFrame {
                first: reader.pose(),
                second: reader.pose(),
            })
            .collect();
        Ok(Self { frames })
    }
}

impl From<&DiceRecording> for Recording {
    fn from(recording: &DiceRecording) -> Self {
        Recording {
            bytes: recording.to_bytes(),
        }
    }
}

impl TryFrom<&Recording> for DiceRecording {
    type Error = RecordingError;

    fn try_from(recording: &Recording) -> Result<Self, Self::Error> {
        Self::from_bytes(&recording.bytes)
    }
}

fn write_pose(bytes: &mut Vec<u8>, pose: &DiePose) {
    let rotation = pose.rotation.quaternion();
    let floats = [
        pose.position.x,
        pose.position.y,
        pose.position.z,
        rotation.i,
        rotation.j,
        rotation.k,
        rotation.w,
    ];
    for float in floats {
        bytes.extend_from_slice(&float.to_le_bytes());
    }
}

/// Reads a recording's bytes front to back.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let taken = self.bytes.get(self.at..self.at + count)?;
        self.at += count;
        Some(taken)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// The next float; the caller has checked the length, so a missing one reads as 0.
    fn f32(&mut self) -> f32 {
        self.take(4)
            .and_then(|bytes| bytes.try_into().ok())
            .map_or(0.0, f32::from_le_bytes)
    }

    fn pose(&mut self) -> DiePose {
        let position = Vec3::new(self.f32(), self.f32(), self.f32());
        let (i, j, k, w) = (self.f32(), self.f32(), self.f32(), self.f32());
        DiePose {
            position,
            rotation: UnitQuaternion::new_unchecked(Quaternion::new(w, i, j, k)),
        }
    }
}
