use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Number of samples kept in the live telemetry rolling window.
pub const HISTORY_CAPACITY: usize = 90;

/// Maximum samples stored in an active Flight Recorder session.
pub const MAX_RECORDED_SAMPLES: usize = 3600;

/// Sampling intervals inspired by TMOG's high-frequency telemetry cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RefreshRate {
    Fast250ms,
    Balanced500ms,
    #[default]
    Normal1s,
    Low2s,
}

impl RefreshRate {
    pub fn duration(self) -> Duration {
        match self {
            Self::Fast250ms => Duration::from_millis(250),
            Self::Balanced500ms => Duration::from_millis(500),
            Self::Normal1s => Duration::from_millis(1000),
            Self::Low2s => Duration::from_millis(2000),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fast250ms => "250ms",
            Self::Balanced500ms => "500ms",
            Self::Normal1s => "1.0s",
            Self::Low2s => "2.0s",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Fast250ms => Self::Balanced500ms,
            Self::Balanced500ms => Self::Normal1s,
            Self::Normal1s => Self::Low2s,
            Self::Low2s => Self::Fast250ms,
        }
    }
}

/// Responsive layout tier driven by the live window viewport width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutTier {
    Compact,
    Medium,
    Wide,
}

impl LayoutTier {
    pub fn from_width(width_px: f32) -> Self {
        if width_px < 900.0 {
            Self::Compact
        } else if width_px < 1180.0 {
            Self::Medium
        } else {
            Self::Wide
        }
    }
}

