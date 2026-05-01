use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LatencyPoint {
    BinanceWs,
    InternalCommunication,
    PolymarketRelay,
    PostSendValidation,
}

impl LatencyPoint {
    pub const BINANCE_WS: &'static str = "BINANCE_WS";
    pub const INTERNAL_COMMUNICATION: &'static str = "INTERNAL_COMMUNICATION";
    pub const POLYMARKET_RELAY: &'static str = "POLYMARKET_RELAY";
    pub const POST_SEND_VALIDATION: &'static str = "POST_SEND_VALIDATION";

    pub const REQUIRED: [Self; 4] = [
        Self::BinanceWs,
        Self::InternalCommunication,
        Self::PolymarketRelay,
        Self::PostSendValidation,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BinanceWs => Self::BINANCE_WS,
            Self::InternalCommunication => Self::INTERNAL_COMMUNICATION,
            Self::PolymarketRelay => Self::POLYMARKET_RELAY,
            Self::PostSendValidation => Self::POST_SEND_VALIDATION,
        }
    }
}

impl fmt::Display for LatencyPoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriticalLatencyAction {
    EvaluateEntry,
    StartDryRun,
    SubmitOrder,
    ValidatePostSend,
    CancelOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyFailureAction {
    AbortOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencySample {
    pub point: LatencyPoint,
    pub observed_ms: u64,
}

impl LatencySample {
    pub const fn validate(&self) -> Result<(), LatencyMeasurementError> {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndToEndLatencySnapshot {
    pub bot_id: String,
    pub timestamp_unix_ms: u64,
    pub max_allowed_latency_ms: u64,
    pub binance_ws_latency_ms: u64,
    pub internal_communication_latency_ms: u64,
    pub polymarket_relay_latency_ms: u64,
    pub post_send_validation_latency_ms: u64,
}

impl EndToEndLatencySnapshot {
    pub fn from_samples(
        bot_id: &str,
        timestamp_unix_ms: u64,
        max_allowed_latency_ms: u64,
        samples: &[LatencySample],
    ) -> Result<Self, LatencyMeasurementError> {
        if bot_id.trim().is_empty() {
            return Err(LatencyMeasurementError::MissingField {
                field: LatencyMeasurementField::BotId,
            });
        }

        if timestamp_unix_ms == 0 {
            return Err(LatencyMeasurementError::MissingField {
                field: LatencyMeasurementField::Timestamp,
            });
        }

        if max_allowed_latency_ms == 0 {
            return Err(LatencyMeasurementError::InvalidLatencyLimit);
        }

        let mut values: [Option<u64>; 4] = [None; 4];

        for sample in samples {
            sample.validate()?;
            values[latency_point_index(sample.point)] = Some(sample.observed_ms);
        }

        for point in LatencyPoint::REQUIRED {
            if values[latency_point_index(point)].is_none() {
                return Err(LatencyMeasurementError::RequiredPointMissing { point });
            }
        }

        let snapshot = Self {
            bot_id: bot_id.to_string(),
            timestamp_unix_ms,
            max_allowed_latency_ms,
            binance_ws_latency_ms: values[latency_point_index(LatencyPoint::BinanceWs)]
                .unwrap_or_default(),
            internal_communication_latency_ms: values
                [latency_point_index(LatencyPoint::InternalCommunication)]
            .unwrap_or_default(),
            polymarket_relay_latency_ms: values[latency_point_index(LatencyPoint::PolymarketRelay)]
                .unwrap_or_default(),
            post_send_validation_latency_ms: values
                [latency_point_index(LatencyPoint::PostSendValidation)]
            .unwrap_or_default(),
        };

        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), LatencyMeasurementError> {
        if self.bot_id.trim().is_empty() {
            return Err(LatencyMeasurementError::MissingField {
                field: LatencyMeasurementField::BotId,
            });
        }

        if self.timestamp_unix_ms == 0 {
            return Err(LatencyMeasurementError::MissingField {
                field: LatencyMeasurementField::Timestamp,
            });
        }

        if self.max_allowed_latency_ms == 0 {
            return Err(LatencyMeasurementError::InvalidLatencyLimit);
        }

        if let Some((point, observed_ms)) = self.first_exceeded_point() {
            return Err(LatencyMeasurementError::LatencyExceeded {
                point,
                observed_ms,
                max_allowed_ms: self.max_allowed_latency_ms,
                action: LatencyFailureAction::AbortOperation,
            });
        }

        Ok(())
    }

    pub const fn total_latency_ms(&self) -> u64 {
        self.binance_ws_latency_ms
            + self.internal_communication_latency_ms
            + self.polymarket_relay_latency_ms
            + self.post_send_validation_latency_ms
    }

    pub const fn max_point_latency_ms(&self) -> u64 {
        max4(
            self.binance_ws_latency_ms,
            self.internal_communication_latency_ms,
            self.polymarket_relay_latency_ms,
            self.post_send_validation_latency_ms,
        )
    }

    fn first_exceeded_point(&self) -> Option<(LatencyPoint, u64)> {
        [
            (LatencyPoint::BinanceWs, self.binance_ws_latency_ms),
            (
                LatencyPoint::InternalCommunication,
                self.internal_communication_latency_ms,
            ),
            (
                LatencyPoint::PolymarketRelay,
                self.polymarket_relay_latency_ms,
            ),
            (
                LatencyPoint::PostSendValidation,
                self.post_send_validation_latency_ms,
            ),
        ]
        .into_iter()
        .find(|(_, observed_ms)| *observed_ms > self.max_allowed_latency_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyWindow {
    pub snapshots: Vec<EndToEndLatencySnapshot>,
}

impl LatencyWindow {
    pub fn validate_stable(&self) -> Result<(), LatencyMeasurementError> {
        if self.snapshots.is_empty() {
            return Err(LatencyMeasurementError::SnapshotMissing);
        }

        for snapshot in &self.snapshots {
            snapshot.validate()?;
        }

        Ok(())
    }

    pub fn max_observed_latency_ms(&self) -> Result<u64, LatencyMeasurementError> {
        self.validate_stable()?;
        Ok(self
            .snapshots
            .iter()
            .map(EndToEndLatencySnapshot::max_point_latency_ms)
            .max()
            .unwrap_or_default())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyMeasurementField {
    BotId,
    Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyMeasurementError {
    MissingField {
        field: LatencyMeasurementField,
    },
    RequiredPointMissing {
        point: LatencyPoint,
    },
    InvalidLatencyLimit,
    LatencyExceeded {
        point: LatencyPoint,
        observed_ms: u64,
        max_allowed_ms: u64,
        action: LatencyFailureAction,
    },
    SnapshotMissing,
}

impl LatencyMeasurementError {
    pub const fn aborts_critical_action(&self) -> bool {
        true
    }
}

impl fmt::Display for LatencyMeasurementError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => {
                write!(formatter, "latency measurement field {field:?} is missing")
            }
            Self::RequiredPointMissing { point } => {
                write!(formatter, "required latency point {point} is missing")
            }
            Self::InvalidLatencyLimit => formatter.write_str("latency limit is invalid"),
            Self::LatencyExceeded {
                point,
                observed_ms,
                max_allowed_ms,
                action,
            } => {
                write!(
                    formatter,
                    "latency at {point} is {observed_ms}ms and exceeds {max_allowed_ms}ms; required action: {action:?}"
                )
            }
            Self::SnapshotMissing => formatter.write_str("latency snapshot is missing"),
        }
    }
}

impl core::error::Error for LatencyMeasurementError {}

pub fn ensure_latency_allows_critical_action(
    _action: CriticalLatencyAction,
    snapshot: Option<&EndToEndLatencySnapshot>,
) -> Result<(), LatencyMeasurementError> {
    let snapshot = snapshot.ok_or(LatencyMeasurementError::SnapshotMissing)?;
    snapshot.validate()
}

const fn latency_point_index(point: LatencyPoint) -> usize {
    match point {
        LatencyPoint::BinanceWs => 0,
        LatencyPoint::InternalCommunication => 1,
        LatencyPoint::PolymarketRelay => 2,
        LatencyPoint::PostSendValidation => 3,
    }
}

const fn max4(first: u64, second: u64, third: u64, fourth: u64) -> u64 {
    let left = if first >= second { first } else { second };
    let right = if third >= fourth { third } else { fourth };
    if left >= right {
        left
    } else {
        right
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(point: LatencyPoint, observed_ms: u64) -> LatencySample {
        LatencySample { point, observed_ms }
    }

    fn normal_samples() -> [LatencySample; 4] {
        [
            sample(LatencyPoint::BinanceWs, 12),
            sample(LatencyPoint::InternalCommunication, 3),
            sample(LatencyPoint::PolymarketRelay, 42),
            sample(LatencyPoint::PostSendValidation, 18),
        ]
    }

    fn snapshot_with(samples: &[LatencySample]) -> EndToEndLatencySnapshot {
        EndToEndLatencySnapshot::from_samples("bot_btc_5m_001", 1_776_000_000_000, 50, samples)
            .unwrap()
    }

    #[test]
    fn accepts_current_latency_for_critical_decision() {
        let snapshot = snapshot_with(&normal_samples());

        assert_eq!(snapshot.total_latency_ms(), 75);
        assert_eq!(snapshot.max_point_latency_ms(), 42);
        assert_eq!(
            ensure_latency_allows_critical_action(
                CriticalLatencyAction::EvaluateEntry,
                Some(&snapshot)
            ),
            Ok(())
        );
    }

    #[test]
    fn rejects_missing_latency_snapshot() {
        let error = ensure_latency_allows_critical_action(CriticalLatencyAction::SubmitOrder, None)
            .unwrap_err();

        assert_eq!(error, LatencyMeasurementError::SnapshotMissing);
        assert!(error.aborts_critical_action());
    }

    #[test]
    fn rejects_missing_required_latency_point() {
        let samples = [
            sample(LatencyPoint::BinanceWs, 12),
            sample(LatencyPoint::InternalCommunication, 3),
            sample(LatencyPoint::PolymarketRelay, 42),
        ];

        assert_eq!(
            EndToEndLatencySnapshot::from_samples(
                "bot_btc_5m_001",
                1_776_000_000_000,
                50,
                &samples
            ),
            Err(LatencyMeasurementError::RequiredPointMissing {
                point: LatencyPoint::PostSendValidation,
            })
        );
    }

    #[test]
    fn rejects_missing_bot_id() {
        assert_eq!(
            EndToEndLatencySnapshot::from_samples(" ", 1_776_000_000_000, 50, &normal_samples()),
            Err(LatencyMeasurementError::MissingField {
                field: LatencyMeasurementField::BotId,
            })
        );
    }

    #[test]
    fn rejects_missing_timestamp() {
        assert_eq!(
            EndToEndLatencySnapshot::from_samples("bot_btc_5m_001", 0, 50, &normal_samples()),
            Err(LatencyMeasurementError::MissingField {
                field: LatencyMeasurementField::Timestamp,
            })
        );
    }

    #[test]
    fn rejects_invalid_latency_limit() {
        assert_eq!(
            EndToEndLatencySnapshot::from_samples(
                "bot_btc_5m_001",
                1_776_000_000_000,
                0,
                &normal_samples(),
            ),
            Err(LatencyMeasurementError::InvalidLatencyLimit)
        );
    }

    #[test]
    fn rejects_latency_above_limit() {
        let samples = [
            sample(LatencyPoint::BinanceWs, 12),
            sample(LatencyPoint::InternalCommunication, 3),
            sample(LatencyPoint::PolymarketRelay, 51),
            sample(LatencyPoint::PostSendValidation, 18),
        ];

        assert_eq!(
            EndToEndLatencySnapshot::from_samples(
                "bot_btc_5m_001",
                1_776_000_000_000,
                50,
                &samples,
            ),
            Err(LatencyMeasurementError::LatencyExceeded {
                point: LatencyPoint::PolymarketRelay,
                observed_ms: 51,
                max_allowed_ms: 50,
                action: LatencyFailureAction::AbortOperation,
            })
        );
    }

    #[test]
    fn rejects_oscillating_window_when_any_snapshot_exceeds_limit() {
        let stable = snapshot_with(&normal_samples());
        let high_latency = EndToEndLatencySnapshot {
            bot_id: "bot_btc_5m_001".to_string(),
            timestamp_unix_ms: 1_776_000_000_001,
            max_allowed_latency_ms: 50,
            binance_ws_latency_ms: 12,
            internal_communication_latency_ms: 55,
            polymarket_relay_latency_ms: 42,
            post_send_validation_latency_ms: 18,
        };
        let window = LatencyWindow {
            snapshots: vec![stable, high_latency],
        };

        assert_eq!(
            window.validate_stable(),
            Err(LatencyMeasurementError::LatencyExceeded {
                point: LatencyPoint::InternalCommunication,
                observed_ms: 55,
                max_allowed_ms: 50,
                action: LatencyFailureAction::AbortOperation,
            })
        );
    }

    #[test]
    fn accepts_stable_window_and_reports_max_observed_latency() {
        let first = snapshot_with(&normal_samples());
        let second = snapshot_with(&[
            sample(LatencyPoint::BinanceWs, 20),
            sample(LatencyPoint::InternalCommunication, 5),
            sample(LatencyPoint::PolymarketRelay, 45),
            sample(LatencyPoint::PostSendValidation, 11),
        ]);
        let window = LatencyWindow {
            snapshots: vec![first, second],
        };

        assert_eq!(window.validate_stable(), Ok(()));
        assert_eq!(window.max_observed_latency_ms(), Ok(45));
    }

    #[test]
    fn latency_points_render_canonical_names() {
        let cases = [
            (LatencyPoint::BinanceWs, "BINANCE_WS"),
            (
                LatencyPoint::InternalCommunication,
                "INTERNAL_COMMUNICATION",
            ),
            (LatencyPoint::PolymarketRelay, "POLYMARKET_RELAY"),
            (LatencyPoint::PostSendValidation, "POST_SEND_VALIDATION"),
        ];

        for (point, canonical) in cases {
            assert_eq!(point.as_str(), canonical);
            assert_eq!(point.to_string(), canonical);
        }
    }
}
