use crate::operational_mode::OperationalMode;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureFlags {
    pub enable_live_trading: bool,
    pub enable_real_orders: bool,
    pub enable_auto_exit: bool,
}

impl FeatureFlags {
    pub const ENABLE_LIVE_TRADING: &'static str = "ENABLE_LIVE_TRADING";
    pub const ENABLE_REAL_ORDERS: &'static str = "ENABLE_REAL_ORDERS";
    pub const ENABLE_AUTO_EXIT: &'static str = "ENABLE_AUTO_EXIT";

    pub const DEFAULT_SAFE: Self = Self {
        enable_live_trading: false,
        enable_real_orders: false,
        enable_auto_exit: false,
    };

    pub const fn from_optional_values(values: FeatureFlagValues) -> Self {
        Self {
            enable_live_trading: match values.enable_live_trading {
                Some(value) => value,
                None => false,
            },
            enable_real_orders: match values.enable_real_orders {
                Some(value) => value,
                None => false,
            },
            enable_auto_exit: match values.enable_auto_exit {
                Some(value) => value,
                None => false,
            },
        }
    }
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self::DEFAULT_SAFE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FeatureFlagValues {
    pub enable_live_trading: Option<bool>,
    pub enable_real_orders: Option<bool>,
    pub enable_auto_exit: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FeatureFlagAuthorization {
    pub live_trading_authorized: bool,
    pub real_orders_authorized: bool,
    pub auto_exit_authorized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureFlagViolation {
    LiveTradingFlagUnauthorized,
    RealOrdersFlagUnauthorized,
    AutoExitFlagUnauthorized,
    RealOrdersRequireLiveTradingFlag,
    LiveTradingFlagIncompatibleWithMode,
    RealOrdersFlagIncompatibleWithMode,
    AutoExitFlagIncompatibleWithMode,
}

impl fmt::Display for FeatureFlagViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::LiveTradingFlagUnauthorized => {
                "ENABLE_LIVE_TRADING requires explicit authorization"
            }
            Self::RealOrdersFlagUnauthorized => {
                "ENABLE_REAL_ORDERS requires explicit authorization"
            }
            Self::AutoExitFlagUnauthorized => "ENABLE_AUTO_EXIT requires explicit authorization",
            Self::RealOrdersRequireLiveTradingFlag => {
                "ENABLE_REAL_ORDERS requires ENABLE_LIVE_TRADING"
            }
            Self::LiveTradingFlagIncompatibleWithMode => {
                "ENABLE_LIVE_TRADING is incompatible with this operational mode"
            }
            Self::RealOrdersFlagIncompatibleWithMode => {
                "ENABLE_REAL_ORDERS is incompatible with this operational mode"
            }
            Self::AutoExitFlagIncompatibleWithMode => {
                "ENABLE_AUTO_EXIT is incompatible with this operational mode"
            }
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for FeatureFlagViolation {}

pub fn ensure_feature_flags_allowed(
    mode: OperationalMode,
    flags: FeatureFlags,
    authorization: FeatureFlagAuthorization,
) -> Result<(), FeatureFlagViolation> {
    ensure_feature_flags_authorized(flags, authorization)?;
    ensure_feature_flags_compatible_with_mode(mode, flags)?;

    if flags.enable_real_orders && !flags.enable_live_trading {
        return Err(FeatureFlagViolation::RealOrdersRequireLiveTradingFlag);
    }

    Ok(())
}

fn ensure_feature_flags_authorized(
    flags: FeatureFlags,
    authorization: FeatureFlagAuthorization,
) -> Result<(), FeatureFlagViolation> {
    if flags.enable_live_trading && !authorization.live_trading_authorized {
        return Err(FeatureFlagViolation::LiveTradingFlagUnauthorized);
    }

    if flags.enable_real_orders && !authorization.real_orders_authorized {
        return Err(FeatureFlagViolation::RealOrdersFlagUnauthorized);
    }

    if flags.enable_auto_exit && !authorization.auto_exit_authorized {
        return Err(FeatureFlagViolation::AutoExitFlagUnauthorized);
    }

    Ok(())
}

fn ensure_feature_flags_compatible_with_mode(
    mode: OperationalMode,
    flags: FeatureFlags,
) -> Result<(), FeatureFlagViolation> {
    match mode {
        OperationalMode::Simulation | OperationalMode::PaperTrading => {
            if flags.enable_live_trading {
                return Err(FeatureFlagViolation::LiveTradingFlagIncompatibleWithMode);
            }

            if flags.enable_real_orders {
                return Err(FeatureFlagViolation::RealOrdersFlagIncompatibleWithMode);
            }

            if flags.enable_auto_exit {
                return Err(FeatureFlagViolation::AutoExitFlagIncompatibleWithMode);
            }

            Ok(())
        }
        OperationalMode::LiveTrading => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ensure_feature_flags_allowed, FeatureFlagAuthorization, FeatureFlagValues,
        FeatureFlagViolation, FeatureFlags,
    };
    use crate::operational_mode::OperationalMode;

    #[test]
    fn defaults_are_safe_when_flags_are_absent() {
        assert_eq!(FeatureFlags::default(), FeatureFlags::DEFAULT_SAFE);
        assert_eq!(
            FeatureFlags::from_optional_values(FeatureFlagValues::default()),
            FeatureFlags {
                enable_live_trading: false,
                enable_real_orders: false,
                enable_auto_exit: false,
            }
        );
    }

    #[test]
    fn exposes_required_feature_flag_names() {
        assert_eq!(FeatureFlags::ENABLE_LIVE_TRADING, "ENABLE_LIVE_TRADING");
        assert_eq!(FeatureFlags::ENABLE_REAL_ORDERS, "ENABLE_REAL_ORDERS");
        assert_eq!(FeatureFlags::ENABLE_AUTO_EXIT, "ENABLE_AUTO_EXIT");
    }

    #[test]
    fn rejects_true_flags_without_authorization() {
        let flags = FeatureFlags {
            enable_live_trading: true,
            enable_real_orders: false,
            enable_auto_exit: false,
        };

        assert_eq!(
            ensure_feature_flags_allowed(
                OperationalMode::LiveTrading,
                flags,
                FeatureFlagAuthorization::default(),
            ),
            Err(FeatureFlagViolation::LiveTradingFlagUnauthorized)
        );
    }

    #[test]
    fn rejects_real_orders_without_live_trading_flag() {
        let flags = FeatureFlags {
            enable_live_trading: false,
            enable_real_orders: true,
            enable_auto_exit: false,
        };
        let authorization = FeatureFlagAuthorization {
            real_orders_authorized: true,
            ..FeatureFlagAuthorization::default()
        };

        assert_eq!(
            ensure_feature_flags_allowed(OperationalMode::LiveTrading, flags, authorization),
            Err(FeatureFlagViolation::RealOrdersRequireLiveTradingFlag)
        );
    }

    #[test]
    fn rejects_live_trading_flags_in_simulation() {
        let flags = FeatureFlags {
            enable_live_trading: true,
            enable_real_orders: false,
            enable_auto_exit: false,
        };
        let authorization = FeatureFlagAuthorization {
            live_trading_authorized: true,
            ..FeatureFlagAuthorization::default()
        };

        assert_eq!(
            ensure_feature_flags_allowed(OperationalMode::Simulation, flags, authorization),
            Err(FeatureFlagViolation::LiveTradingFlagIncompatibleWithMode)
        );
    }

    #[test]
    fn rejects_real_order_flags_in_paper_trading() {
        let flags = FeatureFlags {
            enable_live_trading: false,
            enable_real_orders: true,
            enable_auto_exit: false,
        };
        let authorization = FeatureFlagAuthorization {
            real_orders_authorized: true,
            ..FeatureFlagAuthorization::default()
        };

        assert_eq!(
            ensure_feature_flags_allowed(OperationalMode::PaperTrading, flags, authorization),
            Err(FeatureFlagViolation::RealOrdersFlagIncompatibleWithMode)
        );
    }

    #[test]
    fn accepts_all_false_flags_in_non_live_modes() {
        assert_eq!(
            ensure_feature_flags_allowed(
                OperationalMode::Simulation,
                FeatureFlags::DEFAULT_SAFE,
                FeatureFlagAuthorization::default(),
            ),
            Ok(())
        );
        assert_eq!(
            ensure_feature_flags_allowed(
                OperationalMode::PaperTrading,
                FeatureFlags::DEFAULT_SAFE,
                FeatureFlagAuthorization::default(),
            ),
            Ok(())
        );
    }

    #[test]
    fn accepts_live_trading_flags_only_when_authorized_and_consistent() {
        let flags = FeatureFlags {
            enable_live_trading: true,
            enable_real_orders: true,
            enable_auto_exit: true,
        };
        let authorization = FeatureFlagAuthorization {
            live_trading_authorized: true,
            real_orders_authorized: true,
            auto_exit_authorized: true,
        };

        assert_eq!(
            ensure_feature_flags_allowed(OperationalMode::LiveTrading, flags, authorization),
            Ok(())
        );
    }
}
