use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationalMetricKind {
    BinanceWsLatencyMs,
    InternalLatencyMs,
    RelayLatencyMs,
    ErrorCount,
    EventCount,
    FillCount,
    CancellationCount,
    RateLimitHitCount,
    CircuitBreakerTripCount,
}

impl OperationalMetricKind {
    pub const BINANCE_WS_LATENCY_MS: &'static str = "BINANCE_WS_LATENCY_MS";
    pub const INTERNAL_LATENCY_MS: &'static str = "INTERNAL_LATENCY_MS";
    pub const RELAY_LATENCY_MS: &'static str = "RELAY_LATENCY_MS";
    pub const ERROR_COUNT: &'static str = "ERROR_COUNT";
    pub const EVENT_COUNT: &'static str = "EVENT_COUNT";
    pub const FILL_COUNT: &'static str = "FILL_COUNT";
    pub const CANCELLATION_COUNT: &'static str = "CANCELLATION_COUNT";
    pub const RATE_LIMIT_HIT_COUNT: &'static str = "RATE_LIMIT_HIT_COUNT";
    pub const CIRCUIT_BREAKER_TRIP_COUNT: &'static str = "CIRCUIT_BREAKER_TRIP_COUNT";

    pub const REQUIRED: [Self; 9] = [
        Self::BinanceWsLatencyMs,
        Self::InternalLatencyMs,
        Self::RelayLatencyMs,
        Self::ErrorCount,
        Self::EventCount,
        Self::FillCount,
        Self::CancellationCount,
        Self::RateLimitHitCount,
        Self::CircuitBreakerTripCount,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BinanceWsLatencyMs => Self::BINANCE_WS_LATENCY_MS,
            Self::InternalLatencyMs => Self::INTERNAL_LATENCY_MS,
            Self::RelayLatencyMs => Self::RELAY_LATENCY_MS,
            Self::ErrorCount => Self::ERROR_COUNT,
            Self::EventCount => Self::EVENT_COUNT,
            Self::FillCount => Self::FILL_COUNT,
            Self::CancellationCount => Self::CANCELLATION_COUNT,
            Self::RateLimitHitCount => Self::RATE_LIMIT_HIT_COUNT,
            Self::CircuitBreakerTripCount => Self::CIRCUIT_BREAKER_TRIP_COUNT,
        }
    }
}

impl fmt::Display for OperationalMetricKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationalMetricRecord {
    pub bot_id: String,
    pub timestamp_unix_ms: u64,
    pub kind: OperationalMetricKind,
    pub value: u64,
}

impl OperationalMetricRecord {
    pub fn validate(&self) -> Result<(), OperationalMetricsError> {
        if self.bot_id.trim().is_empty() {
            return Err(OperationalMetricsError::MissingField {
                field: OperationalMetricField::BotId,
            });
        }

        if self.timestamp_unix_ms == 0 {
            return Err(OperationalMetricsError::MissingField {
                field: OperationalMetricField::Timestamp,
            });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationalMetricsSnapshot {
    pub bot_id: String,
    pub timestamp_unix_ms: u64,
    pub binance_ws_latency_ms: u64,
    pub internal_latency_ms: u64,
    pub relay_latency_ms: u64,
    pub error_count: u64,
    pub event_count: u64,
    pub fill_count: u64,
    pub cancellation_count: u64,
    pub rate_limit_hit_count: u64,
    pub circuit_breaker_trip_count: u64,
}

impl OperationalMetricsSnapshot {
    pub fn from_records(
        bot_id: &str,
        records: &[OperationalMetricRecord],
    ) -> Result<Self, OperationalMetricsError> {
        if bot_id.trim().is_empty() {
            return Err(OperationalMetricsError::MissingField {
                field: OperationalMetricField::BotId,
            });
        }

        let mut values: [Option<u64>; 9] = [None; 9];
        let mut timestamp_unix_ms = 0;

        for record in records {
            record.validate()?;

            if record.bot_id != bot_id {
                return Err(OperationalMetricsError::BotMismatch);
            }

            timestamp_unix_ms = timestamp_unix_ms.max(record.timestamp_unix_ms);
            values[metric_index(record.kind)] = Some(record.value);
        }

        for kind in OperationalMetricKind::REQUIRED {
            if values[metric_index(kind)].is_none() {
                return Err(OperationalMetricsError::RequiredMetricMissing { kind });
            }
        }

        let snapshot = Self {
            bot_id: bot_id.to_string(),
            timestamp_unix_ms,
            binance_ws_latency_ms: values[metric_index(OperationalMetricKind::BinanceWsLatencyMs)]
                .unwrap_or_default(),
            internal_latency_ms: values[metric_index(OperationalMetricKind::InternalLatencyMs)]
                .unwrap_or_default(),
            relay_latency_ms: values[metric_index(OperationalMetricKind::RelayLatencyMs)]
                .unwrap_or_default(),
            error_count: values[metric_index(OperationalMetricKind::ErrorCount)]
                .unwrap_or_default(),
            event_count: values[metric_index(OperationalMetricKind::EventCount)]
                .unwrap_or_default(),
            fill_count: values[metric_index(OperationalMetricKind::FillCount)].unwrap_or_default(),
            cancellation_count: values[metric_index(OperationalMetricKind::CancellationCount)]
                .unwrap_or_default(),
            rate_limit_hit_count: values[metric_index(OperationalMetricKind::RateLimitHitCount)]
                .unwrap_or_default(),
            circuit_breaker_trip_count: values
                [metric_index(OperationalMetricKind::CircuitBreakerTripCount)]
            .unwrap_or_default(),
        };

        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn validate(&self) -> Result<(), OperationalMetricsError> {
        if self.bot_id.trim().is_empty() {
            return Err(OperationalMetricsError::MissingField {
                field: OperationalMetricField::BotId,
            });
        }

        if self.timestamp_unix_ms == 0 {
            return Err(OperationalMetricsError::MissingField {
                field: OperationalMetricField::Timestamp,
            });
        }

        if self.event_count == 0 {
            return Err(OperationalMetricsError::InvalidCounter {
                counter: OperationalMetricKind::EventCount,
            });
        }

        if self.error_count > self.event_count {
            return Err(OperationalMetricsError::CounterInconsistent {
                counter: OperationalMetricKind::ErrorCount,
                reference: OperationalMetricKind::EventCount,
            });
        }

        Ok(())
    }

    pub fn error_rate_bps(&self) -> Result<u64, OperationalMetricsError> {
        self.validate()?;
        Ok(self.error_count.saturating_mul(10_000) / self.event_count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalMetricField {
    BotId,
    Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalMetricsError {
    MissingField {
        field: OperationalMetricField,
    },
    RequiredMetricMissing {
        kind: OperationalMetricKind,
    },
    InvalidCounter {
        counter: OperationalMetricKind,
    },
    CounterInconsistent {
        counter: OperationalMetricKind,
        reference: OperationalMetricKind,
    },
    BotMismatch,
    SnapshotMissing,
}

impl OperationalMetricsError {
    pub const fn blocks_real_operation(&self) -> bool {
        true
    }
}

impl fmt::Display for OperationalMetricsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => {
                write!(formatter, "operational metric field {field:?} is missing")
            }
            Self::RequiredMetricMissing { kind } => {
                write!(formatter, "required operational metric {kind} is missing")
            }
            Self::InvalidCounter { counter } => {
                write!(formatter, "operational metric counter {counter} is invalid")
            }
            Self::CounterInconsistent { counter, reference } => {
                write!(
                    formatter,
                    "operational metric counter {counter} is inconsistent with {reference}"
                )
            }
            Self::BotMismatch => formatter.write_str("operational metric belongs to another bot"),
            Self::SnapshotMissing => formatter.write_str("operational metrics snapshot is missing"),
        }
    }
}

impl core::error::Error for OperationalMetricsError {}

pub fn ensure_operational_metrics_available(
    snapshot: Option<&OperationalMetricsSnapshot>,
) -> Result<(), OperationalMetricsError> {
    let snapshot = snapshot.ok_or(OperationalMetricsError::SnapshotMissing)?;
    snapshot.validate()
}

const fn metric_index(kind: OperationalMetricKind) -> usize {
    match kind {
        OperationalMetricKind::BinanceWsLatencyMs => 0,
        OperationalMetricKind::InternalLatencyMs => 1,
        OperationalMetricKind::RelayLatencyMs => 2,
        OperationalMetricKind::ErrorCount => 3,
        OperationalMetricKind::EventCount => 4,
        OperationalMetricKind::FillCount => 5,
        OperationalMetricKind::CancellationCount => 6,
        OperationalMetricKind::RateLimitHitCount => 7,
        OperationalMetricKind::CircuitBreakerTripCount => 8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(kind: OperationalMetricKind, value: u64) -> OperationalMetricRecord {
        OperationalMetricRecord {
            bot_id: "bot_btc_5m_001".to_string(),
            timestamp_unix_ms: 1_776_000_000_000,
            kind,
            value,
        }
    }

    fn records(values: [(OperationalMetricKind, u64); 9]) -> Vec<OperationalMetricRecord> {
        values
            .into_iter()
            .map(|(kind, value)| record(kind, value))
            .collect()
    }

    fn normal_records() -> Vec<OperationalMetricRecord> {
        records([
            (OperationalMetricKind::BinanceWsLatencyMs, 12),
            (OperationalMetricKind::InternalLatencyMs, 3),
            (OperationalMetricKind::RelayLatencyMs, 40),
            (OperationalMetricKind::ErrorCount, 0),
            (OperationalMetricKind::EventCount, 100),
            (OperationalMetricKind::FillCount, 2),
            (OperationalMetricKind::CancellationCount, 1),
            (OperationalMetricKind::RateLimitHitCount, 0),
            (OperationalMetricKind::CircuitBreakerTripCount, 0),
        ])
    }

    #[test]
    fn builds_metrics_snapshot_for_bot() {
        let snapshot =
            OperationalMetricsSnapshot::from_records("bot_btc_5m_001", &normal_records()).unwrap();

        assert_eq!(snapshot.bot_id, "bot_btc_5m_001");
        assert_eq!(snapshot.binance_ws_latency_ms, 12);
        assert_eq!(snapshot.internal_latency_ms, 3);
        assert_eq!(snapshot.relay_latency_ms, 40);
        assert_eq!(snapshot.error_rate_bps(), Ok(0));
        assert_eq!(
            ensure_operational_metrics_available(Some(&snapshot)),
            Ok(())
        );
    }

    #[test]
    fn builds_metrics_snapshot_for_failure_scenario() {
        let snapshot = OperationalMetricsSnapshot::from_records(
            "bot_btc_5m_001",
            &records([
                (OperationalMetricKind::BinanceWsLatencyMs, 90),
                (OperationalMetricKind::InternalLatencyMs, 25),
                (OperationalMetricKind::RelayLatencyMs, 140),
                (OperationalMetricKind::ErrorCount, 5),
                (OperationalMetricKind::EventCount, 100),
                (OperationalMetricKind::FillCount, 1),
                (OperationalMetricKind::CancellationCount, 4),
                (OperationalMetricKind::RateLimitHitCount, 2),
                (OperationalMetricKind::CircuitBreakerTripCount, 1),
            ]),
        )
        .unwrap();

        assert_eq!(snapshot.error_rate_bps(), Ok(500));
        assert_eq!(snapshot.rate_limit_hit_count, 2);
        assert_eq!(snapshot.circuit_breaker_trip_count, 1);
    }

    #[test]
    fn rejects_missing_required_metric() {
        let mut records = normal_records();
        records.retain(|record| record.kind != OperationalMetricKind::RelayLatencyMs);

        assert_eq!(
            OperationalMetricsSnapshot::from_records("bot_btc_5m_001", &records),
            Err(OperationalMetricsError::RequiredMetricMissing {
                kind: OperationalMetricKind::RelayLatencyMs,
            })
        );
    }

    #[test]
    fn rejects_metric_without_bot_id() {
        let mut records = normal_records();
        records[0].bot_id = " ".to_string();

        assert_eq!(
            OperationalMetricsSnapshot::from_records("bot_btc_5m_001", &records),
            Err(OperationalMetricsError::MissingField {
                field: OperationalMetricField::BotId,
            })
        );
    }

    #[test]
    fn rejects_metric_without_timestamp() {
        let mut records = normal_records();
        records[0].timestamp_unix_ms = 0;

        assert_eq!(
            OperationalMetricsSnapshot::from_records("bot_btc_5m_001", &records),
            Err(OperationalMetricsError::MissingField {
                field: OperationalMetricField::Timestamp,
            })
        );
    }

    #[test]
    fn rejects_metric_from_another_bot() {
        let mut records = normal_records();
        records[0].bot_id = "bot_other".to_string();

        assert_eq!(
            OperationalMetricsSnapshot::from_records("bot_btc_5m_001", &records),
            Err(OperationalMetricsError::BotMismatch)
        );
    }

    #[test]
    fn rejects_zero_event_counter() {
        let mut records = normal_records();
        records
            .iter_mut()
            .find(|record| record.kind == OperationalMetricKind::EventCount)
            .unwrap()
            .value = 0;

        assert_eq!(
            OperationalMetricsSnapshot::from_records("bot_btc_5m_001", &records),
            Err(OperationalMetricsError::InvalidCounter {
                counter: OperationalMetricKind::EventCount,
            })
        );
    }

    #[test]
    fn rejects_error_count_greater_than_event_count() {
        let mut records = normal_records();
        records
            .iter_mut()
            .find(|record| record.kind == OperationalMetricKind::ErrorCount)
            .unwrap()
            .value = 101;

        assert_eq!(
            OperationalMetricsSnapshot::from_records("bot_btc_5m_001", &records),
            Err(OperationalMetricsError::CounterInconsistent {
                counter: OperationalMetricKind::ErrorCount,
                reference: OperationalMetricKind::EventCount,
            })
        );
    }

    #[test]
    fn blocks_real_operation_when_snapshot_is_missing() {
        let error = ensure_operational_metrics_available(None).unwrap_err();

        assert_eq!(error, OperationalMetricsError::SnapshotMissing);
        assert!(error.blocks_real_operation());
    }

    #[test]
    fn required_metric_kinds_render_canonical_names() {
        let cases = [
            (
                OperationalMetricKind::BinanceWsLatencyMs,
                "BINANCE_WS_LATENCY_MS",
            ),
            (
                OperationalMetricKind::InternalLatencyMs,
                "INTERNAL_LATENCY_MS",
            ),
            (OperationalMetricKind::RelayLatencyMs, "RELAY_LATENCY_MS"),
            (OperationalMetricKind::ErrorCount, "ERROR_COUNT"),
            (OperationalMetricKind::EventCount, "EVENT_COUNT"),
            (OperationalMetricKind::FillCount, "FILL_COUNT"),
            (
                OperationalMetricKind::CancellationCount,
                "CANCELLATION_COUNT",
            ),
            (
                OperationalMetricKind::RateLimitHitCount,
                "RATE_LIMIT_HIT_COUNT",
            ),
            (
                OperationalMetricKind::CircuitBreakerTripCount,
                "CIRCUIT_BREAKER_TRIP_COUNT",
            ),
        ];

        for (kind, canonical) in cases {
            assert_eq!(kind.as_str(), canonical);
            assert_eq!(kind.to_string(), canonical);
        }
    }
}
