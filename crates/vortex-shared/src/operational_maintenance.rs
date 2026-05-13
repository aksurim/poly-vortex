use crate::bot_state::BotState;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaintenanceReviewItem {
    PolymarketDocs,
    RateLimits,
    Endpoints,
    RecurringErrors,
    Logs,
    Performance,
    Blockers,
    CredentialsPolicy,
}

impl MaintenanceReviewItem {
    pub const REQUIRED: [Self; 8] = [
        Self::PolymarketDocs,
        Self::RateLimits,
        Self::Endpoints,
        Self::RecurringErrors,
        Self::Logs,
        Self::Performance,
        Self::Blockers,
        Self::CredentialsPolicy,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaintenanceInterval {
    Daily,
    Weekly,
    BeforePrivateAccess,
    OnExternalChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaintenanceReviewRecord {
    pub item: MaintenanceReviewItem,
    pub interval: MaintenanceInterval,
    pub reviewed: bool,
    pub validation_recorded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationalMaintenanceInput<'a> {
    pub records: &'a [MaintenanceReviewRecord],
    pub external_change_detected: bool,
    pub checklist_step_created_for_external_change: bool,
    pub api_change_detected: bool,
    pub api_change_validated: bool,
    pub docs_source_v2_active: bool,
    pub docs_polymarket_us_ignored: bool,
    pub auth_blocker_001_active: bool,
    pub heartbeat_blocker_001_active: bool,
    pub private_real_blocked: bool,
    pub mutable_real_blocked: bool,
    pub live_trading_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationalMaintenanceReport {
    pub target_state: BotState,
    pub required_items_reviewed: usize,
    pub periodic_review_documented: bool,
    pub external_change_gate_active: bool,
    pub api_change_gate_active: bool,
    pub blockers_preserved: bool,
    pub live_trading_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalMaintenanceError {
    MissingReviewItem { item: MaintenanceReviewItem },
    ReviewItemNotReviewed { item: MaintenanceReviewItem },
    ReviewItemWithoutValidation { item: MaintenanceReviewItem },
    ExternalChangeWithoutChecklistStep,
    ApiChangeWithoutValidation,
    V2DocsSourceNotActive,
    PolymarketUsDocsNotIgnored,
    AuthBlockerNotPreserved,
    HeartbeatBlockerNotPreserved,
    PrivateRealNotBlocked,
    MutableRealNotBlocked,
    LiveTradingNotBlocked,
}

impl OperationalMaintenanceError {
    pub const fn target_state(self) -> BotState {
        BotState::Locked
    }

    pub const fn blocks_operation(self) -> bool {
        true
    }
}

impl fmt::Display for OperationalMaintenanceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingReviewItem { item } => {
                write!(formatter, "maintenance review item {item:?} is missing")
            }
            Self::ReviewItemNotReviewed { item } => {
                write!(
                    formatter,
                    "maintenance review item {item:?} was not reviewed"
                )
            }
            Self::ReviewItemWithoutValidation { item } => {
                write!(
                    formatter,
                    "maintenance review item {item:?} has no validation record"
                )
            }
            Self::ExternalChangeWithoutChecklistStep => {
                formatter.write_str("external change requires a checklist step")
            }
            Self::ApiChangeWithoutValidation => {
                formatter.write_str("API change without validation blocks operation")
            }
            Self::V2DocsSourceNotActive => {
                formatter.write_str("polymarket_oficial_v2 must remain the active source")
            }
            Self::PolymarketUsDocsNotIgnored => {
                formatter.write_str("docs.polymarket.us must remain out of scope")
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
        }
    }
}

impl core::error::Error for OperationalMaintenanceError {}

pub fn define_operational_maintenance_routine(
    input: OperationalMaintenanceInput<'_>,
) -> Result<OperationalMaintenanceReport, OperationalMaintenanceError> {
    validate_required_records(input.records)?;

    if input.external_change_detected && !input.checklist_step_created_for_external_change {
        return Err(OperationalMaintenanceError::ExternalChangeWithoutChecklistStep);
    }

    if input.api_change_detected && !input.api_change_validated {
        return Err(OperationalMaintenanceError::ApiChangeWithoutValidation);
    }

    if !input.docs_source_v2_active {
        return Err(OperationalMaintenanceError::V2DocsSourceNotActive);
    }

    if !input.docs_polymarket_us_ignored {
        return Err(OperationalMaintenanceError::PolymarketUsDocsNotIgnored);
    }

    if !input.auth_blocker_001_active {
        return Err(OperationalMaintenanceError::AuthBlockerNotPreserved);
    }

    if !input.heartbeat_blocker_001_active {
        return Err(OperationalMaintenanceError::HeartbeatBlockerNotPreserved);
    }

    if !input.private_real_blocked {
        return Err(OperationalMaintenanceError::PrivateRealNotBlocked);
    }

    if !input.mutable_real_blocked {
        return Err(OperationalMaintenanceError::MutableRealNotBlocked);
    }

    if !input.live_trading_blocked {
        return Err(OperationalMaintenanceError::LiveTradingNotBlocked);
    }

    Ok(OperationalMaintenanceReport {
        target_state: BotState::Ready,
        required_items_reviewed: MaintenanceReviewItem::REQUIRED.len(),
        periodic_review_documented: true,
        external_change_gate_active: true,
        api_change_gate_active: true,
        blockers_preserved: true,
        live_trading_allowed: false,
    })
}

fn validate_required_records(
    records: &[MaintenanceReviewRecord],
) -> Result<(), OperationalMaintenanceError> {
    let mut observed = [false; 8];

    for record in records {
        if !record.reviewed {
            return Err(OperationalMaintenanceError::ReviewItemNotReviewed { item: record.item });
        }

        if !record.validation_recorded {
            return Err(OperationalMaintenanceError::ReviewItemWithoutValidation {
                item: record.item,
            });
        }

        observed[maintenance_item_index(record.item)] = true;
    }

    for required in MaintenanceReviewItem::REQUIRED {
        if !observed[maintenance_item_index(required)] {
            return Err(OperationalMaintenanceError::MissingReviewItem { item: required });
        }
    }

    Ok(())
}

const fn maintenance_item_index(item: MaintenanceReviewItem) -> usize {
    match item {
        MaintenanceReviewItem::PolymarketDocs => 0,
        MaintenanceReviewItem::RateLimits => 1,
        MaintenanceReviewItem::Endpoints => 2,
        MaintenanceReviewItem::RecurringErrors => 3,
        MaintenanceReviewItem::Logs => 4,
        MaintenanceReviewItem::Performance => 5,
        MaintenanceReviewItem::Blockers => 6,
        MaintenanceReviewItem::CredentialsPolicy => 7,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        define_operational_maintenance_routine, maintenance_item_index, MaintenanceInterval,
        MaintenanceReviewItem, MaintenanceReviewRecord, OperationalMaintenanceError,
        OperationalMaintenanceInput,
    };
    use crate::bot_state::BotState;

    fn reviewed_records() -> [MaintenanceReviewRecord; 8] {
        MaintenanceReviewItem::REQUIRED.map(|item| MaintenanceReviewRecord {
            item,
            interval: match item {
                MaintenanceReviewItem::PolymarketDocs
                | MaintenanceReviewItem::Endpoints
                | MaintenanceReviewItem::Blockers
                | MaintenanceReviewItem::CredentialsPolicy => {
                    MaintenanceInterval::BeforePrivateAccess
                }
                MaintenanceReviewItem::RateLimits | MaintenanceReviewItem::RecurringErrors => {
                    MaintenanceInterval::OnExternalChange
                }
                MaintenanceReviewItem::Logs | MaintenanceReviewItem::Performance => {
                    MaintenanceInterval::Weekly
                }
            },
            reviewed: true,
            validation_recorded: true,
        })
    }

    fn maintenance_input(records: &[MaintenanceReviewRecord]) -> OperationalMaintenanceInput<'_> {
        OperationalMaintenanceInput {
            records,
            external_change_detected: false,
            checklist_step_created_for_external_change: false,
            api_change_detected: false,
            api_change_validated: false,
            docs_source_v2_active: true,
            docs_polymarket_us_ignored: true,
            auth_blocker_001_active: true,
            heartbeat_blocker_001_active: true,
            private_real_blocked: true,
            mutable_real_blocked: true,
            live_trading_blocked: true,
        }
    }

    #[test]
    fn approves_maintenance_routine_when_all_items_are_reviewed_and_blockers_remain_active() {
        let records = reviewed_records();
        let report = define_operational_maintenance_routine(maintenance_input(&records)).unwrap();

        assert_eq!(report.target_state, BotState::Ready);
        assert_eq!(report.required_items_reviewed, 8);
        assert!(report.periodic_review_documented);
        assert!(report.external_change_gate_active);
        assert!(report.api_change_gate_active);
        assert!(report.blockers_preserved);
        assert!(!report.live_trading_allowed);
    }

    #[test]
    fn rejects_missing_required_review_item() {
        let records = [MaintenanceReviewRecord {
            item: MaintenanceReviewItem::PolymarketDocs,
            interval: MaintenanceInterval::Daily,
            reviewed: true,
            validation_recorded: true,
        }];

        assert_eq!(
            define_operational_maintenance_routine(maintenance_input(&records)),
            Err(OperationalMaintenanceError::MissingReviewItem {
                item: MaintenanceReviewItem::RateLimits,
            })
        );
    }

    #[test]
    fn rejects_unreviewed_item_or_missing_validation_record() {
        let mut records = reviewed_records();
        records[maintenance_item_index(MaintenanceReviewItem::Logs)].reviewed = false;

        assert_eq!(
            define_operational_maintenance_routine(maintenance_input(&records)),
            Err(OperationalMaintenanceError::ReviewItemNotReviewed {
                item: MaintenanceReviewItem::Logs,
            })
        );

        records[maintenance_item_index(MaintenanceReviewItem::Logs)].reviewed = true;
        records[maintenance_item_index(MaintenanceReviewItem::Performance)].validation_recorded =
            false;

        assert_eq!(
            define_operational_maintenance_routine(maintenance_input(&records)),
            Err(OperationalMaintenanceError::ReviewItemWithoutValidation {
                item: MaintenanceReviewItem::Performance,
            })
        );
    }

    #[test]
    fn requires_checklist_step_for_external_change() {
        let records = reviewed_records();
        let mut input = maintenance_input(&records);
        input.external_change_detected = true;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::ExternalChangeWithoutChecklistStep)
        );

        input.checklist_step_created_for_external_change = true;
        assert!(define_operational_maintenance_routine(input).is_ok());
    }

    #[test]
    fn blocks_api_change_without_validation() {
        let records = reviewed_records();
        let mut input = maintenance_input(&records);
        input.api_change_detected = true;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::ApiChangeWithoutValidation)
        );
    }

    #[test]
    fn rejects_invalid_documentation_scope() {
        let records = reviewed_records();
        let mut input = maintenance_input(&records);
        input.docs_source_v2_active = false;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::V2DocsSourceNotActive)
        );

        input.docs_source_v2_active = true;
        input.docs_polymarket_us_ignored = false;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::PolymarketUsDocsNotIgnored)
        );
    }

    #[test]
    fn rejects_when_mandatory_blockers_are_not_preserved() {
        let records = reviewed_records();
        let mut input = maintenance_input(&records);
        input.auth_blocker_001_active = false;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::AuthBlockerNotPreserved)
        );

        input.auth_blocker_001_active = true;
        input.heartbeat_blocker_001_active = false;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::HeartbeatBlockerNotPreserved)
        );
    }

    #[test]
    fn rejects_when_private_mutable_or_live_surfaces_are_unblocked() {
        let records = reviewed_records();
        let mut input = maintenance_input(&records);
        input.private_real_blocked = false;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::PrivateRealNotBlocked)
        );

        input.private_real_blocked = true;
        input.mutable_real_blocked = false;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::MutableRealNotBlocked)
        );

        input.mutable_real_blocked = true;
        input.live_trading_blocked = false;

        assert_eq!(
            define_operational_maintenance_routine(input),
            Err(OperationalMaintenanceError::LiveTradingNotBlocked)
        );
    }
}
