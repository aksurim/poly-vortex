//! Shared types and calculations crate.
//!
//! Boundary: shared internal types and neutral utilities.
//! This crate must not access network, storage, credentials, or application crates.

pub mod audit_log;
pub mod binance_ws_connection;
pub mod bot_event;
pub mod bot_state;
pub mod configuration;
pub mod controlled_test_environment;
pub mod credentials;
pub mod database_boundary;
pub mod database_entities;
pub mod feature_flags;
pub mod internal_load_latency;
pub mod latency_measurement;
pub mod log_redaction;
pub mod market_data_broadcast;
pub mod market_data_normalization;
pub mod operational_failure_review;
pub mod operational_maintenance;
pub mod operational_metrics;
pub mod operational_mode;
pub mod operational_readiness;
pub mod order_audit_trail;
pub mod polymarket_market_data;
pub mod polymarket_market_ws;
pub mod polymarket_user_ws;
pub mod rate_limit_policy;
pub mod reconciliation;
pub mod secret_storage;
pub mod time_sync;
pub mod timeout_policy;
