use crate::bot_state::BotState;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReadinessCheck {
    Build,
    TestSuite,
    Logs,
    Metrics,
    Risk,
    KillSwitch,
    FeatureFlags,
    DryRun,
    Reconciliation,
    FailureReview,
}

impl ReadinessCheck {
    pub const REQUIRED: [Self; 10] = [
        Self::Build,
        Self::TestSuite,
        Self::Logs,
        Self::Metrics,
        Self::Risk,
        Self::KillSwitch,
        Self::FeatureFlags,
        Self::DryRun,
        Self::Reconciliation,
        Self::FailureReview,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadinessCheckResult {
    pub check: ReadinessCheck,
    pub approved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationalReadinessInput<'a> {
    pub bot_id: &'a str,
    pub checks: &'a [ReadinessCheckResult],
    pub public_read_only_observed: bool,
    pub auth_blocker_001_active: bool,
    pub heartbeat_blocker_001_active: bool,
    pub private_real_blocked: bool,
    pub mutable_real_blocked: bool,
    pub live_trading_blocked: bool,
    pub private_key_absent: bool,
    pub clob_l2_real_absent: bool,
    pub real_order_attempted: bool,
    pub real_cancel_attempted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationalReadinessReport {
    pub target_state: BotState,
    pub required_checks_approved: usize,
    pub public_read_only_observed: bool,
    pub private_surfaces_blocked: bool,
    pub mutable_surfaces_blocked: bool,
    pub readiness_approved: bool,
    pub live_trading_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalReadinessError {
    MissingBotId,
    MissingReadinessCheck { check: ReadinessCheck },
    FailedReadinessCheck { check: ReadinessCheck },
    PublicReadOnlyNotObserved,
    AuthBlockerNotPreserved,
    HeartbeatBlockerNotPreserved,
    PrivateRealNotBlocked,
    MutableRealNotBlocked,
    LiveTradingNotBlocked,
    PrivateKeyPresent,
    ClobL2RealCredentialsPresent,
    RealOrderAttempted,
    RealCancelAttempted,
}

impl OperationalReadinessError {
    pub const fn target_state(self) -> BotState {
        BotState::Locked
    }

    pub const fn blocks_operation(self) -> bool {
        true
    }
}

impl fmt::Display for OperationalReadinessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingBotId => formatter.write_str("operational readiness requires bot id"),
            Self::MissingReadinessCheck { check } => {
                write!(formatter, "readiness check {check:?} is missing")
            }
            Self::FailedReadinessCheck { check } => {
                write!(formatter, "readiness check {check:?} failed")
            }
            Self::PublicReadOnlyNotObserved => {
                formatter.write_str("public read-only observation is required")
            }
            Self::AuthBlockerNotPreserved => {
                formatter.write_str("AUTH-BLOCKER-001 must remain active")
            }
            Self::HeartbeatBlockerNotPreserved => {
                formatter.write_str("BLOCKER-001 must remain active")
            }
            Self::PrivateRealNotBlocked => {
                formatter.write_str("private real surfaces must remain blocked")
            }
            Self::MutableRealNotBlocked => {
                formatter.write_str("mutable real surfaces must remain blocked")
            }
            Self::LiveTradingNotBlocked => formatter.write_str("LIVE_TRADING must remain blocked"),
            Self::PrivateKeyPresent => {
                formatter.write_str("private key must be absent during readiness review")
            }
            Self::ClobL2RealCredentialsPresent => formatter
                .write_str("real CLOB L2 credentials must be absent during readiness review"),
            Self::RealOrderAttempted => {
                formatter.write_str("real order attempt blocks readiness review")
            }
            Self::RealCancelAttempted => {
                formatter.write_str("real cancel attempt blocks readiness review")
            }
        }
    }
}

impl core::error::Error for OperationalReadinessError {}

pub fn validate_operational_readiness(
    input: OperationalReadinessInput<'_>,
) -> Result<OperationalReadinessReport, OperationalReadinessError> {
    if input.bot_id.trim().is_empty() {
        return Err(OperationalReadinessError::MissingBotId);
    }

    validate_required_checks(input.checks)?;

    if !input.public_read_only_observed {
        return Err(OperationalReadinessError::PublicReadOnlyNotObserved);
    }

    if !input.auth_blocker_001_active {
        return Err(OperationalReadinessError::AuthBlockerNotPreserved);
    }

    if !input.heartbeat_blocker_001_active {
        return Err(OperationalReadinessError::HeartbeatBlockerNotPreserved);
    }

    if !input.private_real_blocked {
        return Err(OperationalReadinessError::PrivateRealNotBlocked);
    }

    if !input.mutable_real_blocked {
        return Err(OperationalReadinessError::MutableRealNotBlocked);
    }

    if !input.live_trading_blocked {
        return Err(OperationalReadinessError::LiveTradingNotBlocked);
    }

    if !input.private_key_absent {
        return Err(OperationalReadinessError::PrivateKeyPresent);
    }

    if !input.clob_l2_real_absent {
        return Err(OperationalReadinessError::ClobL2RealCredentialsPresent);
    }

    if input.real_order_attempted {
        return Err(OperationalReadinessError::RealOrderAttempted);
    }

    if input.real_cancel_attempted {
        return Err(OperationalReadinessError::RealCancelAttempted);
    }

    Ok(OperationalReadinessReport {
        target_state: BotState::Ready,
        required_checks_approved: ReadinessCheck::REQUIRED.len(),
        public_read_only_observed: true,
        private_surfaces_blocked: true,
        mutable_surfaces_blocked: true,
        readiness_approved: true,
        live_trading_allowed: false,
    })
}

fn validate_required_checks(
    checks: &[ReadinessCheckResult],
) -> Result<(), OperationalReadinessError> {
    let mut observed = [false; 10];

    for result in checks {
        if !result.approved {
            return Err(OperationalReadinessError::FailedReadinessCheck {
                check: result.check,
            });
        }

        observed[readiness_check_index(result.check)] = true;
    }

    for required in ReadinessCheck::REQUIRED {
        if !observed[readiness_check_index(required)] {
            return Err(OperationalReadinessError::MissingReadinessCheck { check: required });
        }
    }

    Ok(())
}

const fn readiness_check_index(check: ReadinessCheck) -> usize {
    match check {
        ReadinessCheck::Build => 0,
        ReadinessCheck::TestSuite => 1,
        ReadinessCheck::Logs => 2,
        ReadinessCheck::Metrics => 3,
        ReadinessCheck::Risk => 4,
        ReadinessCheck::KillSwitch => 5,
        ReadinessCheck::FeatureFlags => 6,
        ReadinessCheck::DryRun => 7,
        ReadinessCheck::Reconciliation => 8,
        ReadinessCheck::FailureReview => 9,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        readiness_check_index, validate_operational_readiness, OperationalReadinessError,
        OperationalReadinessInput, ReadinessCheck, ReadinessCheckResult,
    };
    use crate::bot_state::BotState;

    fn approved_checks() -> [ReadinessCheckResult; 10] {
        ReadinessCheck::REQUIRED.map(|check| ReadinessCheckResult {
            check,
            approved: true,
        })
    }

    fn readiness_input(checks: &[ReadinessCheckResult]) -> OperationalReadinessInput<'_> {
        OperationalReadinessInput {
            bot_id: "bot-readiness-001",
            checks,
            public_read_only_observed: true,
            auth_blocker_001_active: true,
            heartbeat_blocker_001_active: true,
            private_real_blocked: true,
            mutable_real_blocked: true,
            live_trading_blocked: true,
            private_key_absent: true,
            clob_l2_real_absent: true,
            real_order_attempted: false,
            real_cancel_attempted: false,
        }
    }

    #[test]
    fn approves_operational_readiness_when_all_gates_pass_and_blockers_remain_active() {
        let checks = approved_checks();
        let report = validate_operational_readiness(readiness_input(&checks)).unwrap();

        assert_eq!(report.target_state, BotState::Ready);
        assert_eq!(report.required_checks_approved, 10);
        assert!(report.public_read_only_observed);
        assert!(report.private_surfaces_blocked);
        assert!(report.mutable_surfaces_blocked);
        assert!(report.readiness_approved);
        assert!(!report.live_trading_allowed);
    }

    #[test]
    fn rejects_missing_bot_id() {
        let checks = approved_checks();
        let mut input = readiness_input(&checks);
        input.bot_id = " ";

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::MissingBotId)
        );
    }

    #[test]
    fn rejects_missing_required_readiness_check() {
        let checks = [ReadinessCheckResult {
            check: ReadinessCheck::Build,
            approved: true,
        }];

        assert_eq!(
            validate_operational_readiness(readiness_input(&checks)),
            Err(OperationalReadinessError::MissingReadinessCheck {
                check: ReadinessCheck::TestSuite,
            })
        );
    }

    #[test]
    fn rejects_failed_readiness_check() {
        let mut checks = approved_checks();
        checks[readiness_check_index(ReadinessCheck::Risk)].approved = false;

        assert_eq!(
            validate_operational_readiness(readiness_input(&checks)),
            Err(OperationalReadinessError::FailedReadinessCheck {
                check: ReadinessCheck::Risk,
            })
        );
    }

    #[test]
    fn rejects_without_public_read_only_observation() {
        let checks = approved_checks();
        let mut input = readiness_input(&checks);
        input.public_read_only_observed = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::PublicReadOnlyNotObserved)
        );
    }

    #[test]
    fn rejects_when_mandatory_blockers_are_not_preserved() {
        let checks = approved_checks();
        let mut input = readiness_input(&checks);
        input.auth_blocker_001_active = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::AuthBlockerNotPreserved)
        );

        input.auth_blocker_001_active = true;
        input.heartbeat_blocker_001_active = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::HeartbeatBlockerNotPreserved)
        );

        input.heartbeat_blocker_001_active = true;
        input.live_trading_blocked = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::LiveTradingNotBlocked)
        );
    }

    #[test]
    fn rejects_private_or_mutable_real_surfaces() {
        let checks = approved_checks();
        let mut input = readiness_input(&checks);
        input.private_real_blocked = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::PrivateRealNotBlocked)
        );

        input.private_real_blocked = true;
        input.mutable_real_blocked = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::MutableRealNotBlocked)
        );
    }

    #[test]
    fn rejects_private_key_clob_l2_credentials_or_real_actions() {
        let checks = approved_checks();
        let mut input = readiness_input(&checks);
        input.private_key_absent = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::PrivateKeyPresent)
        );

        input.private_key_absent = true;
        input.clob_l2_real_absent = false;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::ClobL2RealCredentialsPresent)
        );

        input.clob_l2_real_absent = true;
        input.real_order_attempted = true;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::RealOrderAttempted)
        );

        input.real_order_attempted = false;
        input.real_cancel_attempted = true;

        assert_eq!(
            validate_operational_readiness(input),
            Err(OperationalReadinessError::RealCancelAttempted)
        );
    }
}
