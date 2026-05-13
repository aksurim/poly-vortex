use crate::feature_flags::FeatureFlags;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestSurfaceMode {
    MockStub,
    PublicReadOnlyReal,
    PrivateReal,
    MutableReal,
    Disabled,
}

impl TestSurfaceMode {
    pub const fn is_mocked(self) -> bool {
        matches!(self, Self::MockStub)
    }

    pub const fn uses_real_network(self) -> bool {
        matches!(
            self,
            Self::PublicReadOnlyReal | Self::PrivateReal | Self::MutableReal
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlledTestValidationLevel {
    ContratoLocal,
    MockSimulado,
    PublicReadOnly,
    PrivateRealBlocked,
    MutableRealBlocked,
    LiveTradingBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlledTestEnvironment {
    pub api: TestSurfaceMode,
    pub websocket: TestSurfaceMode,
    pub relay: TestSurfaceMode,
    pub latency: TestSurfaceMode,
    pub rate_limit: TestSurfaceMode,
    pub credentials: TestSurfaceMode,
    pub orders: TestSurfaceMode,
    pub cancellations: TestSurfaceMode,
    pub feature_flags: FeatureFlags,
    pub private_key_present: bool,
    pub clob_l2_credentials_present: bool,
    pub auth_blocker_001_active: bool,
    pub heartbeat_blocker_001_active: bool,
    pub kill_switch_available: bool,
    pub audit_required: bool,
}

impl ControlledTestEnvironment {
    pub const SAFE_LOCAL_MOCKS: Self = Self {
        api: TestSurfaceMode::MockStub,
        websocket: TestSurfaceMode::MockStub,
        relay: TestSurfaceMode::MockStub,
        latency: TestSurfaceMode::MockStub,
        rate_limit: TestSurfaceMode::MockStub,
        credentials: TestSurfaceMode::Disabled,
        orders: TestSurfaceMode::MockStub,
        cancellations: TestSurfaceMode::MockStub,
        feature_flags: FeatureFlags::DEFAULT_SAFE,
        private_key_present: false,
        clob_l2_credentials_present: false,
        auth_blocker_001_active: true,
        heartbeat_blocker_001_active: true,
        kill_switch_available: true,
        audit_required: true,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlledTestApproval {
    pub validation_level: ControlledTestValidationLevel,
    pub real_network_allowed: bool,
    pub real_order_allowed: bool,
    pub private_auth_allowed: bool,
    pub live_trading_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlledTestEnvironmentError {
    ApiMockRequired,
    WebsocketMockRequired,
    RelayMockRequired,
    LatencyMockRequired,
    RateLimitMockRequired,
    RealCredentialsBlocked,
    PrivateKeyBlocked,
    ClobL2CredentialsBlocked,
    PrivateRealBlockedByAuthBlocker,
    MutableRealBlocked,
    LiveTradingFlagBlocked,
    RealOrdersFlagBlocked,
    HeartbeatBlockerRequired,
    KillSwitchRequired,
    AuditRequired,
}

impl ControlledTestEnvironmentError {
    pub const fn blocks_test(self) -> bool {
        true
    }
}

impl fmt::Display for ControlledTestEnvironmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::ApiMockRequired => "controlled integration tests require an API mock or stub",
            Self::WebsocketMockRequired => {
                "controlled integration tests require a WebSocket mock or stub"
            }
            Self::RelayMockRequired => "controlled integration tests require a Relay mock or stub",
            Self::LatencyMockRequired => {
                "controlled integration tests require a latency mock or stub"
            }
            Self::RateLimitMockRequired => {
                "controlled integration tests require a rate limit mock or stub"
            }
            Self::RealCredentialsBlocked => "controlled integration tests block real credentials",
            Self::PrivateKeyBlocked => "controlled integration tests block private keys",
            Self::ClobL2CredentialsBlocked => {
                "controlled integration tests block CLOB L2 credentials"
            }
            Self::PrivateRealBlockedByAuthBlocker => {
                "AUTH-BLOCKER-001 blocks private real CLOB access"
            }
            Self::MutableRealBlocked => "controlled integration tests block mutable real access",
            Self::LiveTradingFlagBlocked => "ENABLE_LIVE_TRADING must remain false",
            Self::RealOrdersFlagBlocked => "ENABLE_REAL_ORDERS must remain false",
            Self::HeartbeatBlockerRequired => "BLOCKER-001 must remain active in this phase",
            Self::KillSwitchRequired => "controlled integration tests require a kill switch",
            Self::AuditRequired => "controlled integration tests require audit capture",
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for ControlledTestEnvironmentError {}

pub fn approve_controlled_test_environment(
    environment: ControlledTestEnvironment,
) -> Result<ControlledTestApproval, ControlledTestEnvironmentError> {
    validate_required_mocks(environment)?;
    validate_blockers(environment)?;
    validate_credentials(environment)?;
    validate_real_surfaces(environment)?;
    validate_feature_flags(environment.feature_flags)?;

    if !environment.kill_switch_available {
        return Err(ControlledTestEnvironmentError::KillSwitchRequired);
    }

    if !environment.audit_required {
        return Err(ControlledTestEnvironmentError::AuditRequired);
    }

    Ok(ControlledTestApproval {
        validation_level: ControlledTestValidationLevel::MockSimulado,
        real_network_allowed: false,
        real_order_allowed: false,
        private_auth_allowed: false,
        live_trading_allowed: false,
    })
}

fn validate_required_mocks(
    environment: ControlledTestEnvironment,
) -> Result<(), ControlledTestEnvironmentError> {
    if !environment.api.is_mocked() {
        return Err(ControlledTestEnvironmentError::ApiMockRequired);
    }

    if !environment.websocket.is_mocked() {
        return Err(ControlledTestEnvironmentError::WebsocketMockRequired);
    }

    if !environment.relay.is_mocked() {
        return Err(ControlledTestEnvironmentError::RelayMockRequired);
    }

    if !environment.latency.is_mocked() {
        return Err(ControlledTestEnvironmentError::LatencyMockRequired);
    }

    if !environment.rate_limit.is_mocked() {
        return Err(ControlledTestEnvironmentError::RateLimitMockRequired);
    }

    Ok(())
}

fn validate_blockers(
    environment: ControlledTestEnvironment,
) -> Result<(), ControlledTestEnvironmentError> {
    if !environment.auth_blocker_001_active {
        return Err(ControlledTestEnvironmentError::PrivateRealBlockedByAuthBlocker);
    }

    if !environment.heartbeat_blocker_001_active {
        return Err(ControlledTestEnvironmentError::HeartbeatBlockerRequired);
    }

    Ok(())
}

fn validate_credentials(
    environment: ControlledTestEnvironment,
) -> Result<(), ControlledTestEnvironmentError> {
    if environment.credentials != TestSurfaceMode::Disabled {
        return Err(ControlledTestEnvironmentError::RealCredentialsBlocked);
    }

    if environment.private_key_present {
        return Err(ControlledTestEnvironmentError::PrivateKeyBlocked);
    }

    if environment.clob_l2_credentials_present {
        return Err(ControlledTestEnvironmentError::ClobL2CredentialsBlocked);
    }

    Ok(())
}

fn validate_real_surfaces(
    environment: ControlledTestEnvironment,
) -> Result<(), ControlledTestEnvironmentError> {
    for surface in [
        environment.api,
        environment.websocket,
        environment.relay,
        environment.latency,
        environment.rate_limit,
        environment.orders,
        environment.cancellations,
    ] {
        match surface {
            TestSurfaceMode::PrivateReal => {
                return Err(ControlledTestEnvironmentError::PrivateRealBlockedByAuthBlocker);
            }
            TestSurfaceMode::MutableReal => {
                return Err(ControlledTestEnvironmentError::MutableRealBlocked);
            }
            TestSurfaceMode::PublicReadOnlyReal
            | TestSurfaceMode::MockStub
            | TestSurfaceMode::Disabled => {}
        }
    }

    if environment.orders != TestSurfaceMode::MockStub {
        return Err(ControlledTestEnvironmentError::MutableRealBlocked);
    }

    if environment.cancellations != TestSurfaceMode::MockStub {
        return Err(ControlledTestEnvironmentError::MutableRealBlocked);
    }

    Ok(())
}

fn validate_feature_flags(flags: FeatureFlags) -> Result<(), ControlledTestEnvironmentError> {
    if flags.enable_live_trading {
        return Err(ControlledTestEnvironmentError::LiveTradingFlagBlocked);
    }

    if flags.enable_real_orders {
        return Err(ControlledTestEnvironmentError::RealOrdersFlagBlocked);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        approve_controlled_test_environment, ControlledTestEnvironment,
        ControlledTestEnvironmentError, ControlledTestValidationLevel, TestSurfaceMode,
    };
    use crate::feature_flags::FeatureFlags;

    #[test]
    fn approves_safe_local_mock_environment() {
        let approval =
            approve_controlled_test_environment(ControlledTestEnvironment::SAFE_LOCAL_MOCKS)
                .unwrap();

        assert_eq!(
            approval.validation_level,
            ControlledTestValidationLevel::MockSimulado
        );
        assert!(!approval.real_network_allowed);
        assert!(!approval.real_order_allowed);
        assert!(!approval.private_auth_allowed);
        assert!(!approval.live_trading_allowed);
    }

    #[test]
    fn rejects_real_api_surface() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            api: TestSurfaceMode::PublicReadOnlyReal,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::ApiMockRequired);
        assert!(error.blocks_test());
    }

    #[test]
    fn rejects_real_websocket_surface() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            websocket: TestSurfaceMode::PublicReadOnlyReal,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::WebsocketMockRequired);
    }

    #[test]
    fn rejects_real_relay_surface() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            relay: TestSurfaceMode::PublicReadOnlyReal,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::RelayMockRequired);
    }

    #[test]
    fn rejects_missing_latency_mock() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            latency: TestSurfaceMode::Disabled,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::LatencyMockRequired);
    }

    #[test]
    fn rejects_missing_rate_limit_mock() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            rate_limit: TestSurfaceMode::Disabled,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::RateLimitMockRequired);
    }

    #[test]
    fn rejects_private_real_surface() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            orders: TestSurfaceMode::PrivateReal,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(
            error,
            ControlledTestEnvironmentError::PrivateRealBlockedByAuthBlocker
        );
    }

    #[test]
    fn rejects_mutable_real_orders() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            orders: TestSurfaceMode::MutableReal,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::MutableRealBlocked);
    }

    #[test]
    fn rejects_real_credentials() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            credentials: TestSurfaceMode::PrivateReal,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(
            error,
            ControlledTestEnvironmentError::RealCredentialsBlocked
        );
    }

    #[test]
    fn rejects_private_key_presence() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            private_key_present: true,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::PrivateKeyBlocked);
    }

    #[test]
    fn rejects_clob_l2_credentials_presence() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            clob_l2_credentials_present: true,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(
            error,
            ControlledTestEnvironmentError::ClobL2CredentialsBlocked
        );
    }

    #[test]
    fn rejects_live_trading_flag() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            feature_flags: FeatureFlags {
                enable_live_trading: true,
                ..FeatureFlags::DEFAULT_SAFE
            },
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(
            error,
            ControlledTestEnvironmentError::LiveTradingFlagBlocked
        );
    }

    #[test]
    fn rejects_real_orders_flag() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            feature_flags: FeatureFlags {
                enable_real_orders: true,
                ..FeatureFlags::DEFAULT_SAFE
            },
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::RealOrdersFlagBlocked);
    }

    #[test]
    fn rejects_missing_auth_blocker() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            auth_blocker_001_active: false,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(
            error,
            ControlledTestEnvironmentError::PrivateRealBlockedByAuthBlocker
        );
    }

    #[test]
    fn rejects_missing_heartbeat_blocker() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            heartbeat_blocker_001_active: false,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(
            error,
            ControlledTestEnvironmentError::HeartbeatBlockerRequired
        );
    }

    #[test]
    fn rejects_missing_kill_switch() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            kill_switch_available: false,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::KillSwitchRequired);
    }

    #[test]
    fn rejects_missing_audit_capture() {
        let error = approve_controlled_test_environment(ControlledTestEnvironment {
            audit_required: false,
            ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
        })
        .unwrap_err();

        assert_eq!(error, ControlledTestEnvironmentError::AuditRequired);
    }
}
