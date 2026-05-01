use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseEngine {
    PostgreSql,
}

impl DatabaseEngine {
    pub const POSTGRESQL: &'static str = "POSTGRESQL";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PostgreSql => Self::POSTGRESQL,
        }
    }
}

impl fmt::Display for DatabaseEngine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabasePurpose {
    Audit,
    Configuration,
}

impl DatabasePurpose {
    pub const AUDIT: &'static str = "AUDIT";
    pub const CONFIGURATION: &'static str = "CONFIGURATION";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Audit => Self::AUDIT,
            Self::Configuration => Self::CONFIGURATION,
        }
    }
}

impl fmt::Display for DatabasePurpose {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseAccessPhase {
    Init,
    Ready,
    RuntimeDecision,
    AuditFlush,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseOperationKind {
    LoadConfiguration,
    WriteAuditLog,
    WriteRiskEvent,
    WriteLatencyMetric,
    ReadForDecision,
    WriteDecisionState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseFailurePolicy {
    BlockInit,
    ContinueWithInMemoryConfig,
    BlockCriticalAuditOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseOperationPolicy {
    pub operation: DatabaseOperationKind,
    pub purpose: DatabasePurpose,
    pub allowed_phase: DatabaseAccessPhase,
    pub failure_policy: DatabaseFailurePolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseBoundaryPolicy {
    pub engine: DatabaseEngine,
    pub operations: Vec<DatabaseOperationPolicy>,
}

impl DatabaseBoundaryPolicy {
    pub fn validate(&self) -> Result<(), DatabaseBoundaryError> {
        if self.engine != DatabaseEngine::PostgreSql {
            return Err(DatabaseBoundaryError::UnsupportedEngine);
        }

        for required in required_operations() {
            if !self.operations.contains(&required) {
                return Err(DatabaseBoundaryError::RequiredOperationMissing {
                    operation: required.operation,
                });
            }
        }

        for operation in &self.operations {
            validate_operation_policy(*operation)?;
        }

        Ok(())
    }

    pub fn policy_for(&self, operation: DatabaseOperationKind) -> Option<&DatabaseOperationPolicy> {
        self.operations
            .iter()
            .find(|policy| policy.operation == operation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseOperationAttempt {
    pub operation: DatabaseOperationKind,
    pub phase: DatabaseAccessPhase,
    pub configuration_loaded_in_memory: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseBoundaryError {
    UnsupportedEngine,
    RequiredOperationMissing {
        operation: DatabaseOperationKind,
    },
    RuntimeDecisionDatabaseAccess {
        operation: DatabaseOperationKind,
    },
    ConfigurationNotLoadedInMemory,
    OperationNotAllowedInPhase {
        operation: DatabaseOperationKind,
        phase: DatabaseAccessPhase,
    },
    OperationNotConfigured {
        operation: DatabaseOperationKind,
    },
}

impl DatabaseBoundaryError {
    pub const fn blocks_operation(&self) -> bool {
        true
    }
}

impl fmt::Display for DatabaseBoundaryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedEngine => formatter.write_str("database engine is unsupported"),
            Self::RequiredOperationMissing { operation } => {
                write!(formatter, "database operation {operation:?} is missing")
            }
            Self::RuntimeDecisionDatabaseAccess { operation } => {
                write!(
                    formatter,
                    "database operation {operation:?} is forbidden during runtime decision"
                )
            }
            Self::ConfigurationNotLoadedInMemory => {
                formatter.write_str("configuration must be loaded in memory before READY")
            }
            Self::OperationNotAllowedInPhase { operation, phase } => {
                write!(
                    formatter,
                    "database operation {operation:?} is not allowed in phase {phase:?}"
                )
            }
            Self::OperationNotConfigured { operation } => {
                write!(
                    formatter,
                    "database operation {operation:?} is not configured"
                )
            }
        }
    }
}

impl core::error::Error for DatabaseBoundaryError {}

pub fn default_database_boundary_policy() -> DatabaseBoundaryPolicy {
    DatabaseBoundaryPolicy {
        engine: DatabaseEngine::PostgreSql,
        operations: required_operations().to_vec(),
    }
}

pub fn ensure_database_operation_allowed(
    policy: &DatabaseBoundaryPolicy,
    attempt: DatabaseOperationAttempt,
) -> Result<(), DatabaseBoundaryError> {
    policy.validate()?;

    if attempt.phase == DatabaseAccessPhase::RuntimeDecision {
        return Err(DatabaseBoundaryError::RuntimeDecisionDatabaseAccess {
            operation: attempt.operation,
        });
    }

    if matches!(
        attempt.phase,
        DatabaseAccessPhase::Ready | DatabaseAccessPhase::AuditFlush
    ) && !attempt.configuration_loaded_in_memory
    {
        return Err(DatabaseBoundaryError::ConfigurationNotLoadedInMemory);
    }

    let operation_policy = policy.policy_for(attempt.operation).ok_or(
        DatabaseBoundaryError::OperationNotConfigured {
            operation: attempt.operation,
        },
    )?;

    if operation_policy.allowed_phase != attempt.phase {
        return Err(DatabaseBoundaryError::OperationNotAllowedInPhase {
            operation: attempt.operation,
            phase: attempt.phase,
        });
    }

    Ok(())
}

const fn required_operations() -> [DatabaseOperationPolicy; 4] {
    [
        DatabaseOperationPolicy {
            operation: DatabaseOperationKind::LoadConfiguration,
            purpose: DatabasePurpose::Configuration,
            allowed_phase: DatabaseAccessPhase::Init,
            failure_policy: DatabaseFailurePolicy::BlockInit,
        },
        DatabaseOperationPolicy {
            operation: DatabaseOperationKind::WriteAuditLog,
            purpose: DatabasePurpose::Audit,
            allowed_phase: DatabaseAccessPhase::AuditFlush,
            failure_policy: DatabaseFailurePolicy::BlockCriticalAuditOperation,
        },
        DatabaseOperationPolicy {
            operation: DatabaseOperationKind::WriteRiskEvent,
            purpose: DatabasePurpose::Audit,
            allowed_phase: DatabaseAccessPhase::AuditFlush,
            failure_policy: DatabaseFailurePolicy::BlockCriticalAuditOperation,
        },
        DatabaseOperationPolicy {
            operation: DatabaseOperationKind::WriteLatencyMetric,
            purpose: DatabasePurpose::Audit,
            allowed_phase: DatabaseAccessPhase::AuditFlush,
            failure_policy: DatabaseFailurePolicy::ContinueWithInMemoryConfig,
        },
    ]
}

fn validate_operation_policy(policy: DatabaseOperationPolicy) -> Result<(), DatabaseBoundaryError> {
    match policy.operation {
        DatabaseOperationKind::ReadForDecision | DatabaseOperationKind::WriteDecisionState => {
            Err(DatabaseBoundaryError::RuntimeDecisionDatabaseAccess {
                operation: policy.operation,
            })
        }
        DatabaseOperationKind::LoadConfiguration => {
            if policy.purpose != DatabasePurpose::Configuration
                || policy.allowed_phase != DatabaseAccessPhase::Init
                || policy.failure_policy != DatabaseFailurePolicy::BlockInit
            {
                return Err(DatabaseBoundaryError::OperationNotAllowedInPhase {
                    operation: policy.operation,
                    phase: policy.allowed_phase,
                });
            }

            Ok(())
        }
        DatabaseOperationKind::WriteAuditLog | DatabaseOperationKind::WriteRiskEvent => {
            if policy.purpose != DatabasePurpose::Audit
                || policy.allowed_phase != DatabaseAccessPhase::AuditFlush
                || policy.failure_policy != DatabaseFailurePolicy::BlockCriticalAuditOperation
            {
                return Err(DatabaseBoundaryError::OperationNotAllowedInPhase {
                    operation: policy.operation,
                    phase: policy.allowed_phase,
                });
            }

            Ok(())
        }
        DatabaseOperationKind::WriteLatencyMetric => {
            if policy.purpose != DatabasePurpose::Audit
                || policy.allowed_phase != DatabaseAccessPhase::AuditFlush
                || policy.failure_policy != DatabaseFailurePolicy::ContinueWithInMemoryConfig
            {
                return Err(DatabaseBoundaryError::OperationNotAllowedInPhase {
                    operation: policy.operation,
                    phase: policy.allowed_phase,
                });
            }

            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_default_postgresql_boundary_policy() {
        let policy = default_database_boundary_policy();

        assert_eq!(policy.engine, DatabaseEngine::PostgreSql);
        assert_eq!(policy.validate(), Ok(()));
        assert_eq!(
            policy.policy_for(DatabaseOperationKind::LoadConfiguration),
            Some(&DatabaseOperationPolicy {
                operation: DatabaseOperationKind::LoadConfiguration,
                purpose: DatabasePurpose::Configuration,
                allowed_phase: DatabaseAccessPhase::Init,
                failure_policy: DatabaseFailurePolicy::BlockInit,
            })
        );
    }

    #[test]
    fn allows_configuration_load_only_during_init() {
        let policy = default_database_boundary_policy();

        assert_eq!(
            ensure_database_operation_allowed(
                &policy,
                DatabaseOperationAttempt {
                    operation: DatabaseOperationKind::LoadConfiguration,
                    phase: DatabaseAccessPhase::Init,
                    configuration_loaded_in_memory: false,
                },
            ),
            Ok(())
        );
    }

    #[test]
    fn rejects_runtime_decision_database_read() {
        let policy = default_database_boundary_policy();

        let error = ensure_database_operation_allowed(
            &policy,
            DatabaseOperationAttempt {
                operation: DatabaseOperationKind::ReadForDecision,
                phase: DatabaseAccessPhase::RuntimeDecision,
                configuration_loaded_in_memory: true,
            },
        )
        .unwrap_err();

        assert_eq!(
            error,
            DatabaseBoundaryError::RuntimeDecisionDatabaseAccess {
                operation: DatabaseOperationKind::ReadForDecision,
            }
        );
        assert!(error.blocks_operation());
    }

    #[test]
    fn rejects_runtime_decision_database_write() {
        let policy = DatabaseBoundaryPolicy {
            engine: DatabaseEngine::PostgreSql,
            operations: {
                let mut operations = required_operations().to_vec();
                operations.push(DatabaseOperationPolicy {
                    operation: DatabaseOperationKind::WriteDecisionState,
                    purpose: DatabasePurpose::Audit,
                    allowed_phase: DatabaseAccessPhase::RuntimeDecision,
                    failure_policy: DatabaseFailurePolicy::ContinueWithInMemoryConfig,
                });
                operations
            },
        };

        assert_eq!(
            policy.validate(),
            Err(DatabaseBoundaryError::RuntimeDecisionDatabaseAccess {
                operation: DatabaseOperationKind::WriteDecisionState,
            })
        );
    }

    #[test]
    fn rejects_ready_without_loaded_in_memory_configuration() {
        let policy = default_database_boundary_policy();

        assert_eq!(
            ensure_database_operation_allowed(
                &policy,
                DatabaseOperationAttempt {
                    operation: DatabaseOperationKind::WriteAuditLog,
                    phase: DatabaseAccessPhase::AuditFlush,
                    configuration_loaded_in_memory: false,
                },
            ),
            Err(DatabaseBoundaryError::ConfigurationNotLoadedInMemory)
        );
    }

    #[test]
    fn allows_audit_flush_after_configuration_is_loaded() {
        let policy = default_database_boundary_policy();

        assert_eq!(
            ensure_database_operation_allowed(
                &policy,
                DatabaseOperationAttempt {
                    operation: DatabaseOperationKind::WriteAuditLog,
                    phase: DatabaseAccessPhase::AuditFlush,
                    configuration_loaded_in_memory: true,
                },
            ),
            Ok(())
        );
    }

    #[test]
    fn rejects_audit_write_during_init() {
        let policy = default_database_boundary_policy();

        assert_eq!(
            ensure_database_operation_allowed(
                &policy,
                DatabaseOperationAttempt {
                    operation: DatabaseOperationKind::WriteAuditLog,
                    phase: DatabaseAccessPhase::Init,
                    configuration_loaded_in_memory: false,
                },
            ),
            Err(DatabaseBoundaryError::OperationNotAllowedInPhase {
                operation: DatabaseOperationKind::WriteAuditLog,
                phase: DatabaseAccessPhase::Init,
            })
        );
    }

    #[test]
    fn rejects_missing_required_operation() {
        let mut policy = default_database_boundary_policy();
        policy
            .operations
            .retain(|operation| operation.operation != DatabaseOperationKind::WriteRiskEvent);

        assert_eq!(
            policy.validate(),
            Err(DatabaseBoundaryError::RequiredOperationMissing {
                operation: DatabaseOperationKind::WriteRiskEvent,
            })
        );
    }

    #[test]
    fn renders_canonical_database_names() {
        assert_eq!(DatabaseEngine::PostgreSql.as_str(), "POSTGRESQL");
        assert_eq!(DatabaseEngine::PostgreSql.to_string(), "POSTGRESQL");
        assert_eq!(DatabasePurpose::Audit.as_str(), "AUDIT");
        assert_eq!(DatabasePurpose::Audit.to_string(), "AUDIT");
        assert_eq!(DatabasePurpose::Configuration.as_str(), "CONFIGURATION");
        assert_eq!(DatabasePurpose::Configuration.to_string(), "CONFIGURATION");
    }
}
