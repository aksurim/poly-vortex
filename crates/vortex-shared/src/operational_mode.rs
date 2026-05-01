use core::fmt;
use core::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationalMode {
    Simulation,
    PaperTrading,
    LiveTrading,
}

impl OperationalMode {
    pub const SIMULATION: &'static str = "SIMULATION";
    pub const PAPER_TRADING: &'static str = "PAPER_TRADING";
    pub const LIVE_TRADING: &'static str = "LIVE_TRADING";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Simulation => Self::SIMULATION,
            Self::PaperTrading => Self::PAPER_TRADING,
            Self::LiveTrading => Self::LIVE_TRADING,
        }
    }

    pub const fn policy(self) -> OperationalModePolicy {
        match self {
            Self::Simulation => OperationalModePolicy {
                allows_private_api: false,
                allows_real_credentials: false,
                allows_real_market_data: false,
                allows_real_account_read_only: false,
                allows_simulated_orders: true,
                allows_simulated_fills: true,
                requires_paper_audit: false,
                allows_real_orders: false,
                depends_on_real_balance: false,
            },
            Self::PaperTrading => OperationalModePolicy {
                allows_private_api: true,
                allows_real_credentials: true,
                allows_real_market_data: true,
                allows_real_account_read_only: true,
                allows_simulated_orders: true,
                allows_simulated_fills: true,
                requires_paper_audit: true,
                allows_real_orders: false,
                depends_on_real_balance: true,
            },
            Self::LiveTrading => OperationalModePolicy {
                allows_private_api: true,
                allows_real_credentials: true,
                allows_real_market_data: true,
                allows_real_account_read_only: true,
                allows_simulated_orders: false,
                allows_simulated_fills: false,
                requires_paper_audit: false,
                allows_real_orders: true,
                depends_on_real_balance: true,
            },
        }
    }

    pub const fn can_reach_execution_engine_for_real_order(self) -> bool {
        self.policy().allows_real_orders
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationalModePolicy {
    pub allows_private_api: bool,
    pub allows_real_credentials: bool,
    pub allows_real_market_data: bool,
    pub allows_real_account_read_only: bool,
    pub allows_simulated_orders: bool,
    pub allows_simulated_fills: bool,
    pub requires_paper_audit: bool,
    pub allows_real_orders: bool,
    pub depends_on_real_balance: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveTradingRequirements {
    pub formal_approval_recorded: bool,
    pub read_only_approved: bool,
    pub dry_run_approved: bool,
    pub enable_live_trading: bool,
    pub enable_real_orders: bool,
    pub heartbeat_blocker_resolved: bool,
}

impl fmt::Display for OperationalMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for OperationalMode {
    type Err = OperationalModeParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            Self::SIMULATION => Ok(Self::Simulation),
            Self::PAPER_TRADING => Ok(Self::PaperTrading),
            Self::LIVE_TRADING => Ok(Self::LiveTrading),
            "" => Err(OperationalModeParseError::Missing),
            _ => Err(OperationalModeParseError::Invalid),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalModeParseError {
    Missing,
    Invalid,
}

impl fmt::Display for OperationalModeParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Missing => "operational mode is required",
            Self::Invalid => "operational mode must be SIMULATION, PAPER_TRADING, or LIVE_TRADING",
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for OperationalModeParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalModeViolation {
    PrivateApiBlocked,
    RealCredentialsBlocked,
    RealMarketDataBlocked,
    RealAccountReadOnlyBlocked,
    SimulatedOrderBlocked,
    SimulatedFillBlocked,
    PaperAuditRequired,
    RealOrderBlocked,
    LiveTradingRequiresLiveMode,
    LiveTradingApprovalMissing,
    LiveTradingReadOnlyMissing,
    LiveTradingDryRunMissing,
    LiveTradingFlagBlocked,
    RealOrdersFlagBlocked,
    HeartbeatBlockerActive,
    RealBalanceDependencyBlocked,
}

impl fmt::Display for OperationalModeViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::PrivateApiBlocked => "operational mode blocks private API access",
            Self::RealCredentialsBlocked => "operational mode blocks real credentials",
            Self::RealMarketDataBlocked => "operational mode blocks real market data",
            Self::RealAccountReadOnlyBlocked => {
                "operational mode blocks real account read-only access"
            }
            Self::SimulatedOrderBlocked => "operational mode blocks simulated orders",
            Self::SimulatedFillBlocked => "operational mode blocks simulated fills",
            Self::PaperAuditRequired => "operational mode requires paper trading audit",
            Self::RealOrderBlocked => "operational mode blocks real orders",
            Self::LiveTradingRequiresLiveMode => {
                "live trading order gate requires LIVE_TRADING mode"
            }
            Self::LiveTradingApprovalMissing => "live trading requires formal approval recorded",
            Self::LiveTradingReadOnlyMissing => "live trading requires read-only approval",
            Self::LiveTradingDryRunMissing => "live trading requires approved dry-run",
            Self::LiveTradingFlagBlocked => "ENABLE_LIVE_TRADING blocks live trading",
            Self::RealOrdersFlagBlocked => "ENABLE_REAL_ORDERS blocks real orders",
            Self::HeartbeatBlockerActive => "BLOCKER-001 blocks live trading real orders",
            Self::RealBalanceDependencyBlocked => {
                "operational mode blocks dependency on real balance"
            }
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for OperationalModeViolation {}

pub fn ensure_private_api_allowed(mode: OperationalMode) -> Result<(), OperationalModeViolation> {
    if mode.policy().allows_private_api {
        Ok(())
    } else {
        Err(OperationalModeViolation::PrivateApiBlocked)
    }
}

pub fn ensure_real_credentials_allowed(
    mode: OperationalMode,
) -> Result<(), OperationalModeViolation> {
    if mode.policy().allows_real_credentials {
        Ok(())
    } else {
        Err(OperationalModeViolation::RealCredentialsBlocked)
    }
}

pub fn ensure_real_market_data_allowed(
    mode: OperationalMode,
) -> Result<(), OperationalModeViolation> {
    if mode.policy().allows_real_market_data {
        Ok(())
    } else {
        Err(OperationalModeViolation::RealMarketDataBlocked)
    }
}

pub fn ensure_real_account_read_only_allowed(
    mode: OperationalMode,
) -> Result<(), OperationalModeViolation> {
    if mode.policy().allows_real_account_read_only {
        Ok(())
    } else {
        Err(OperationalModeViolation::RealAccountReadOnlyBlocked)
    }
}

pub fn ensure_simulated_order_allowed(
    mode: OperationalMode,
) -> Result<(), OperationalModeViolation> {
    if mode.policy().allows_simulated_orders {
        Ok(())
    } else {
        Err(OperationalModeViolation::SimulatedOrderBlocked)
    }
}

pub fn ensure_simulated_fill_allowed(
    mode: OperationalMode,
) -> Result<(), OperationalModeViolation> {
    if mode.policy().allows_simulated_fills {
        Ok(())
    } else {
        Err(OperationalModeViolation::SimulatedFillBlocked)
    }
}

pub fn ensure_paper_audit_required(mode: OperationalMode) -> Result<(), OperationalModeViolation> {
    if mode.policy().requires_paper_audit {
        Ok(())
    } else {
        Err(OperationalModeViolation::PaperAuditRequired)
    }
}

pub fn ensure_real_order_allowed(mode: OperationalMode) -> Result<(), OperationalModeViolation> {
    if mode.policy().allows_real_orders {
        Ok(())
    } else {
        Err(OperationalModeViolation::RealOrderBlocked)
    }
}

pub fn ensure_live_trading_real_order_allowed(
    mode: OperationalMode,
    requirements: LiveTradingRequirements,
) -> Result<(), OperationalModeViolation> {
    if mode != OperationalMode::LiveTrading {
        return Err(OperationalModeViolation::LiveTradingRequiresLiveMode);
    }

    if !requirements.formal_approval_recorded {
        return Err(OperationalModeViolation::LiveTradingApprovalMissing);
    }

    if !requirements.read_only_approved {
        return Err(OperationalModeViolation::LiveTradingReadOnlyMissing);
    }

    if !requirements.dry_run_approved {
        return Err(OperationalModeViolation::LiveTradingDryRunMissing);
    }

    if !requirements.enable_live_trading {
        return Err(OperationalModeViolation::LiveTradingFlagBlocked);
    }

    if !requirements.enable_real_orders {
        return Err(OperationalModeViolation::RealOrdersFlagBlocked);
    }

    if !requirements.heartbeat_blocker_resolved {
        return Err(OperationalModeViolation::HeartbeatBlockerActive);
    }

    ensure_real_order_allowed(mode)
}

pub fn ensure_real_balance_dependency_allowed(
    mode: OperationalMode,
) -> Result<(), OperationalModeViolation> {
    if mode.policy().depends_on_real_balance {
        Ok(())
    } else {
        Err(OperationalModeViolation::RealBalanceDependencyBlocked)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ensure_live_trading_real_order_allowed, ensure_paper_audit_required,
        ensure_private_api_allowed, ensure_real_account_read_only_allowed,
        ensure_real_balance_dependency_allowed, ensure_real_credentials_allowed,
        ensure_real_market_data_allowed, ensure_real_order_allowed, ensure_simulated_fill_allowed,
        ensure_simulated_order_allowed, LiveTradingRequirements, OperationalMode,
        OperationalModeParseError, OperationalModeViolation,
    };
    use core::str::FromStr;

    #[test]
    fn parses_explicit_operational_modes() {
        assert_eq!(
            OperationalMode::from_str("SIMULATION"),
            Ok(OperationalMode::Simulation)
        );
        assert_eq!(
            OperationalMode::from_str("PAPER_TRADING"),
            Ok(OperationalMode::PaperTrading)
        );
        assert_eq!(
            OperationalMode::from_str("LIVE_TRADING"),
            Ok(OperationalMode::LiveTrading)
        );
    }

    #[test]
    fn rejects_missing_operational_mode() {
        assert_eq!(
            OperationalMode::from_str(""),
            Err(OperationalModeParseError::Missing)
        );
    }

    #[test]
    fn rejects_invalid_operational_mode() {
        assert_eq!(
            OperationalMode::from_str("LIVE"),
            Err(OperationalModeParseError::Invalid)
        );
    }

    #[test]
    fn renders_canonical_operational_mode_values() {
        assert_eq!(OperationalMode::Simulation.to_string(), "SIMULATION");
        assert_eq!(OperationalMode::PaperTrading.to_string(), "PAPER_TRADING");
        assert_eq!(OperationalMode::LiveTrading.to_string(), "LIVE_TRADING");
    }

    #[test]
    fn simulation_blocks_private_api_real_credentials_real_orders_and_real_balance() {
        let policy = OperationalMode::Simulation.policy();

        assert!(!policy.allows_private_api);
        assert!(!policy.allows_real_credentials);
        assert!(!policy.allows_real_market_data);
        assert!(!policy.allows_real_account_read_only);
        assert!(policy.allows_simulated_orders);
        assert!(policy.allows_simulated_fills);
        assert!(!policy.requires_paper_audit);
        assert!(!policy.allows_real_orders);
        assert!(!policy.depends_on_real_balance);
    }

    #[test]
    fn simulation_rejects_real_order_before_execution_engine() {
        assert_eq!(
            ensure_real_order_allowed(OperationalMode::Simulation),
            Err(OperationalModeViolation::RealOrderBlocked)
        );
        assert!(!OperationalMode::Simulation.can_reach_execution_engine_for_real_order());
    }

    #[test]
    fn simulation_rejects_private_api_real_credentials_and_real_balance_dependency() {
        assert_eq!(
            ensure_private_api_allowed(OperationalMode::Simulation),
            Err(OperationalModeViolation::PrivateApiBlocked)
        );
        assert_eq!(
            ensure_real_credentials_allowed(OperationalMode::Simulation),
            Err(OperationalModeViolation::RealCredentialsBlocked)
        );
        assert_eq!(
            ensure_real_balance_dependency_allowed(OperationalMode::Simulation),
            Err(OperationalModeViolation::RealBalanceDependencyBlocked)
        );
    }

    #[test]
    fn paper_trading_allows_real_read_only_data_and_simulated_execution() {
        let policy = OperationalMode::PaperTrading.policy();

        assert!(policy.allows_private_api);
        assert!(policy.allows_real_credentials);
        assert!(policy.allows_real_market_data);
        assert!(policy.allows_real_account_read_only);
        assert!(policy.allows_simulated_orders);
        assert!(policy.allows_simulated_fills);
        assert!(policy.requires_paper_audit);
        assert!(!policy.allows_real_orders);
        assert!(policy.depends_on_real_balance);
    }

    #[test]
    fn paper_trading_accepts_real_signal_risk_simulated_order_fill_and_audit() {
        assert_eq!(
            ensure_real_market_data_allowed(OperationalMode::PaperTrading),
            Ok(())
        );
        assert_eq!(
            ensure_real_account_read_only_allowed(OperationalMode::PaperTrading),
            Ok(())
        );
        assert_eq!(
            ensure_real_balance_dependency_allowed(OperationalMode::PaperTrading),
            Ok(())
        );
        assert_eq!(
            ensure_simulated_order_allowed(OperationalMode::PaperTrading),
            Ok(())
        );
        assert_eq!(
            ensure_simulated_fill_allowed(OperationalMode::PaperTrading),
            Ok(())
        );
        assert_eq!(
            ensure_paper_audit_required(OperationalMode::PaperTrading),
            Ok(())
        );
    }

    #[test]
    fn paper_trading_rejects_real_order_before_execution_engine() {
        assert_eq!(
            ensure_real_order_allowed(OperationalMode::PaperTrading),
            Err(OperationalModeViolation::RealOrderBlocked)
        );
        assert!(!OperationalMode::PaperTrading.can_reach_execution_engine_for_real_order());
    }

    #[test]
    fn live_trading_policy_allows_real_inputs_but_not_simulated_execution() {
        let policy = OperationalMode::LiveTrading.policy();

        assert!(policy.allows_private_api);
        assert!(policy.allows_real_credentials);
        assert!(policy.allows_real_market_data);
        assert!(policy.allows_real_account_read_only);
        assert!(!policy.allows_simulated_orders);
        assert!(!policy.allows_simulated_fills);
        assert!(!policy.requires_paper_audit);
        assert!(policy.allows_real_orders);
        assert!(policy.depends_on_real_balance);
    }

    #[test]
    fn live_trading_blocks_real_order_when_flags_are_false() {
        let requirements = LiveTradingRequirements {
            formal_approval_recorded: true,
            read_only_approved: true,
            dry_run_approved: true,
            enable_live_trading: false,
            enable_real_orders: false,
            heartbeat_blocker_resolved: true,
        };

        assert_eq!(
            ensure_live_trading_real_order_allowed(OperationalMode::LiveTrading, requirements),
            Err(OperationalModeViolation::LiveTradingFlagBlocked)
        );
    }

    #[test]
    fn live_trading_blocks_real_order_without_preflight_or_dry_run() {
        let missing_read_only = LiveTradingRequirements {
            formal_approval_recorded: true,
            read_only_approved: false,
            dry_run_approved: true,
            enable_live_trading: true,
            enable_real_orders: true,
            heartbeat_blocker_resolved: true,
        };
        let missing_dry_run = LiveTradingRequirements {
            read_only_approved: true,
            dry_run_approved: false,
            ..missing_read_only
        };

        assert_eq!(
            ensure_live_trading_real_order_allowed(OperationalMode::LiveTrading, missing_read_only),
            Err(OperationalModeViolation::LiveTradingReadOnlyMissing)
        );
        assert_eq!(
            ensure_live_trading_real_order_allowed(OperationalMode::LiveTrading, missing_dry_run),
            Err(OperationalModeViolation::LiveTradingDryRunMissing)
        );
    }

    #[test]
    fn live_trading_remains_blocked_while_heartbeat_blocker_is_active() {
        let requirements = LiveTradingRequirements {
            formal_approval_recorded: true,
            read_only_approved: true,
            dry_run_approved: true,
            enable_live_trading: true,
            enable_real_orders: true,
            heartbeat_blocker_resolved: false,
        };

        assert_eq!(
            ensure_live_trading_real_order_allowed(OperationalMode::LiveTrading, requirements),
            Err(OperationalModeViolation::HeartbeatBlockerActive)
        );
    }

    #[test]
    fn live_trading_allows_real_order_only_after_all_gates_pass() {
        let requirements = LiveTradingRequirements {
            formal_approval_recorded: true,
            read_only_approved: true,
            dry_run_approved: true,
            enable_live_trading: true,
            enable_real_orders: true,
            heartbeat_blocker_resolved: true,
        };

        assert_eq!(
            ensure_live_trading_real_order_allowed(OperationalMode::LiveTrading, requirements),
            Ok(())
        );
    }
}
