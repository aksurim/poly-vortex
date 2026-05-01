use crate::database_boundary::DatabasePurpose;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DatabaseEntityName {
    Bots,
    BotConfigs,
    Orders,
    Fills,
    Positions,
    RiskEvents,
    LatencyMetrics,
    AuditLogs,
    SystemLocks,
}

impl DatabaseEntityName {
    pub const BOTS: &'static str = "bots";
    pub const BOT_CONFIGS: &'static str = "bot_configs";
    pub const ORDERS: &'static str = "orders";
    pub const FILLS: &'static str = "fills";
    pub const POSITIONS: &'static str = "positions";
    pub const RISK_EVENTS: &'static str = "risk_events";
    pub const LATENCY_METRICS: &'static str = "latency_metrics";
    pub const AUDIT_LOGS: &'static str = "audit_logs";
    pub const SYSTEM_LOCKS: &'static str = "system_locks";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bots => Self::BOTS,
            Self::BotConfigs => Self::BOT_CONFIGS,
            Self::Orders => Self::ORDERS,
            Self::Fills => Self::FILLS,
            Self::Positions => Self::POSITIONS,
            Self::RiskEvents => Self::RISK_EVENTS,
            Self::LatencyMetrics => Self::LATENCY_METRICS,
            Self::AuditLogs => Self::AUDIT_LOGS,
            Self::SystemLocks => Self::SYSTEM_LOCKS,
        }
    }
}

impl fmt::Display for DatabaseEntityName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseEntityOwner {
    VortexBot,
    ExecutionEngine,
    RiskEngine,
    Observability,
    SafetyControl,
}

impl DatabaseEntityOwner {
    pub const VORTEX_BOT: &'static str = "vortex-bot";
    pub const EXECUTION_ENGINE: &'static str = "execution-engine";
    pub const RISK_ENGINE: &'static str = "risk-engine";
    pub const OBSERVABILITY: &'static str = "observability";
    pub const SAFETY_CONTROL: &'static str = "safety-control";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VortexBot => Self::VORTEX_BOT,
            Self::ExecutionEngine => Self::EXECUTION_ENGINE,
            Self::RiskEngine => Self::RISK_ENGINE,
            Self::Observability => Self::OBSERVABILITY,
            Self::SafetyControl => Self::SAFETY_CONTROL,
        }
    }
}

impl fmt::Display for DatabaseEntityOwner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseRetentionRule {
    UntilBotDecommissioned,
    VersionedPermanent,
    OperationalAuditMinimumDays(u16),
    UntilResolvedAndAudited,
}

impl DatabaseRetentionRule {
    pub const fn validate(self) -> Result<(), DatabaseEntityError> {
        match self {
            Self::OperationalAuditMinimumDays(0) => Err(DatabaseEntityError::InvalidRetentionRule),
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseEntitySpec {
    pub name: DatabaseEntityName,
    pub purpose: DatabasePurpose,
    pub owner: DatabaseEntityOwner,
    pub retention: DatabaseRetentionRule,
    pub requires_bot_id: bool,
    pub mutable_in_runtime: bool,
}

impl DatabaseEntitySpec {
    pub fn validate(&self) -> Result<(), DatabaseEntityError> {
        self.retention.validate()?;

        if self.mutable_in_runtime {
            return Err(DatabaseEntityError::RuntimeMutationNotAllowed { entity: self.name });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseEntityModel {
    pub entities: Vec<DatabaseEntitySpec>,
}

impl DatabaseEntityModel {
    pub fn validate(&self) -> Result<(), DatabaseEntityError> {
        for required in required_database_entities() {
            if !self.entities.contains(&required) {
                return Err(DatabaseEntityError::RequiredEntityMissing {
                    entity: required.name,
                });
            }
        }

        for entity in &self.entities {
            entity.validate()?;
        }

        Ok(())
    }

    pub fn spec_for(&self, name: DatabaseEntityName) -> Option<&DatabaseEntitySpec> {
        self.entities.iter().find(|entity| entity.name == name)
    }

    pub fn query_by_bot_id_allowed(
        &self,
        name: DatabaseEntityName,
    ) -> Result<(), DatabaseEntityError> {
        let spec = self
            .spec_for(name)
            .ok_or(DatabaseEntityError::EntityNotConfigured { entity: name })?;

        if !spec.requires_bot_id {
            return Err(DatabaseEntityError::BotIdQueryNotSupported { entity: name });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseWriteOutcome {
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseWriteAttempt {
    pub entity: DatabaseEntityName,
    pub has_minimum_fields: bool,
    pub simulated_write_failure: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseEntityError {
    RequiredEntityMissing { entity: DatabaseEntityName },
    EntityNotConfigured { entity: DatabaseEntityName },
    MinimumFieldsMissing { entity: DatabaseEntityName },
    SimulatedWriteFailedRolledBack { entity: DatabaseEntityName },
    BotIdQueryNotSupported { entity: DatabaseEntityName },
    RuntimeMutationNotAllowed { entity: DatabaseEntityName },
    InvalidRetentionRule,
}

impl DatabaseEntityError {
    pub const fn blocks_persistence(&self) -> bool {
        true
    }
}

impl fmt::Display for DatabaseEntityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RequiredEntityMissing { entity } => {
                write!(formatter, "required database entity {entity} is missing")
            }
            Self::EntityNotConfigured { entity } => {
                write!(formatter, "database entity {entity} is not configured")
            }
            Self::MinimumFieldsMissing { entity } => {
                write!(
                    formatter,
                    "database entity {entity} is missing minimum fields"
                )
            }
            Self::SimulatedWriteFailedRolledBack { entity } => {
                write!(
                    formatter,
                    "database write for entity {entity} failed and was rolled back"
                )
            }
            Self::BotIdQueryNotSupported { entity } => {
                write!(
                    formatter,
                    "database entity {entity} does not support query by bot_id"
                )
            }
            Self::RuntimeMutationNotAllowed { entity } => {
                write!(
                    formatter,
                    "database entity {entity} cannot be mutated in runtime decision path"
                )
            }
            Self::InvalidRetentionRule => formatter.write_str("database retention rule is invalid"),
        }
    }
}

impl core::error::Error for DatabaseEntityError {}

pub fn default_database_entity_model() -> DatabaseEntityModel {
    DatabaseEntityModel {
        entities: required_database_entities().to_vec(),
    }
}

pub fn validate_empty_migration_plan(
    model: &DatabaseEntityModel,
) -> Result<(), DatabaseEntityError> {
    model.validate()
}

pub fn simulate_minimum_insert(
    model: &DatabaseEntityModel,
    attempt: DatabaseWriteAttempt,
) -> Result<DatabaseWriteOutcome, DatabaseEntityError> {
    model.validate()?;

    if model.spec_for(attempt.entity).is_none() {
        return Err(DatabaseEntityError::EntityNotConfigured {
            entity: attempt.entity,
        });
    }

    if !attempt.has_minimum_fields {
        return Err(DatabaseEntityError::MinimumFieldsMissing {
            entity: attempt.entity,
        });
    }

    if attempt.simulated_write_failure {
        return Err(DatabaseEntityError::SimulatedWriteFailedRolledBack {
            entity: attempt.entity,
        });
    }

    Ok(DatabaseWriteOutcome::Committed)
}

const fn required_database_entities() -> [DatabaseEntitySpec; 9] {
    [
        DatabaseEntitySpec {
            name: DatabaseEntityName::Bots,
            purpose: DatabasePurpose::Configuration,
            owner: DatabaseEntityOwner::VortexBot,
            retention: DatabaseRetentionRule::UntilBotDecommissioned,
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::BotConfigs,
            purpose: DatabasePurpose::Configuration,
            owner: DatabaseEntityOwner::VortexBot,
            retention: DatabaseRetentionRule::VersionedPermanent,
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::Orders,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::ExecutionEngine,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(365),
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::Fills,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::ExecutionEngine,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(365),
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::Positions,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::RiskEngine,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(365),
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::RiskEvents,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::RiskEngine,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(365),
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::LatencyMetrics,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::Observability,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(180),
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::AuditLogs,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::Observability,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(365),
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
        DatabaseEntitySpec {
            name: DatabaseEntityName::SystemLocks,
            purpose: DatabasePurpose::Configuration,
            owner: DatabaseEntityOwner::SafetyControl,
            retention: DatabaseRetentionRule::UntilResolvedAndAudited,
            requires_bot_id: true,
            mutable_in_runtime: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_default_minimum_database_entity_model() {
        let model = default_database_entity_model();

        assert_eq!(model.entities.len(), 9);
        assert_eq!(model.validate(), Ok(()));
        assert_eq!(
            model.spec_for(DatabaseEntityName::Orders),
            Some(&DatabaseEntitySpec {
                name: DatabaseEntityName::Orders,
                purpose: DatabasePurpose::Audit,
                owner: DatabaseEntityOwner::ExecutionEngine,
                retention: DatabaseRetentionRule::OperationalAuditMinimumDays(365),
                requires_bot_id: true,
                mutable_in_runtime: false,
            })
        );
    }

    #[test]
    fn validates_empty_migration_plan_against_required_entities() {
        let model = default_database_entity_model();

        assert_eq!(validate_empty_migration_plan(&model), Ok(()));
    }

    #[test]
    fn rejects_missing_required_entity() {
        let mut model = default_database_entity_model();
        model
            .entities
            .retain(|entity| entity.name != DatabaseEntityName::SystemLocks);

        assert_eq!(
            model.validate(),
            Err(DatabaseEntityError::RequiredEntityMissing {
                entity: DatabaseEntityName::SystemLocks,
            })
        );
    }

    #[test]
    fn accepts_minimum_insert_for_required_entity() {
        let model = default_database_entity_model();

        assert_eq!(
            simulate_minimum_insert(
                &model,
                DatabaseWriteAttempt {
                    entity: DatabaseEntityName::AuditLogs,
                    has_minimum_fields: true,
                    simulated_write_failure: false,
                },
            ),
            Ok(DatabaseWriteOutcome::Committed)
        );
    }

    #[test]
    fn rejects_minimum_insert_without_required_fields() {
        let model = default_database_entity_model();

        assert_eq!(
            simulate_minimum_insert(
                &model,
                DatabaseWriteAttempt {
                    entity: DatabaseEntityName::Orders,
                    has_minimum_fields: false,
                    simulated_write_failure: false,
                },
            ),
            Err(DatabaseEntityError::MinimumFieldsMissing {
                entity: DatabaseEntityName::Orders,
            })
        );
    }

    #[test]
    fn write_failure_rolls_back() {
        let model = default_database_entity_model();

        let error = simulate_minimum_insert(
            &model,
            DatabaseWriteAttempt {
                entity: DatabaseEntityName::RiskEvents,
                has_minimum_fields: true,
                simulated_write_failure: true,
            },
        )
        .unwrap_err();

        assert_eq!(
            error,
            DatabaseEntityError::SimulatedWriteFailedRolledBack {
                entity: DatabaseEntityName::RiskEvents,
            }
        );
        assert!(error.blocks_persistence());
    }

    #[test]
    fn allows_query_by_bot_id_for_all_required_entities() {
        let model = default_database_entity_model();

        for entity in required_database_entities() {
            assert_eq!(model.query_by_bot_id_allowed(entity.name), Ok(()));
        }
    }

    #[test]
    fn rejects_runtime_mutable_entity_spec() {
        let entity = DatabaseEntitySpec {
            name: DatabaseEntityName::Orders,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::ExecutionEngine,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(365),
            requires_bot_id: true,
            mutable_in_runtime: true,
        };

        assert_eq!(
            entity.validate(),
            Err(DatabaseEntityError::RuntimeMutationNotAllowed {
                entity: DatabaseEntityName::Orders,
            })
        );
    }

    #[test]
    fn rejects_zero_day_retention_rule() {
        let entity = DatabaseEntitySpec {
            name: DatabaseEntityName::LatencyMetrics,
            purpose: DatabasePurpose::Audit,
            owner: DatabaseEntityOwner::Observability,
            retention: DatabaseRetentionRule::OperationalAuditMinimumDays(0),
            requires_bot_id: true,
            mutable_in_runtime: false,
        };

        assert_eq!(
            entity.validate(),
            Err(DatabaseEntityError::InvalidRetentionRule)
        );
    }

    #[test]
    fn renders_canonical_entity_and_owner_names() {
        assert_eq!(DatabaseEntityName::Bots.as_str(), "bots");
        assert_eq!(DatabaseEntityName::BotConfigs.to_string(), "bot_configs");
        assert_eq!(
            DatabaseEntityName::LatencyMetrics.as_str(),
            "latency_metrics"
        );
        assert_eq!(DatabaseEntityName::SystemLocks.to_string(), "system_locks");
        assert_eq!(DatabaseEntityOwner::VortexBot.as_str(), "vortex-bot");
        assert_eq!(
            DatabaseEntityOwner::ExecutionEngine.to_string(),
            "execution-engine"
        );
        assert_eq!(
            DatabaseEntityOwner::SafetyControl.as_str(),
            "safety-control"
        );
    }
}
