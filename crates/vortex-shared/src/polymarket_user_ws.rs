use core::fmt;

pub const POLYMARKET_USER_WS_ENDPOINT: &str = "wss://ws-subscriptions-clob.polymarket.com/ws/user";
pub const POLYMARKET_USER_WS_PING_INTERVAL_SECONDS: u8 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymarketUserWsSubscription {
    pub has_api_key: bool,
    pub has_secret: bool,
    pub has_passphrase: bool,
    pub server_side_only: bool,
    pub markets: Vec<String>,
}

impl PolymarketUserWsSubscription {
    pub const CHANNEL_TYPE: &'static str = "user";

    pub fn validate(&self) -> Result<(), PolymarketUserWsError> {
        if !self.has_api_key || !self.has_secret || !self.has_passphrase {
            return Err(PolymarketUserWsError::AuthenticationMissing);
        }

        if !self.server_side_only {
            return Err(PolymarketUserWsError::ClientSideCredentialsBlocked);
        }

        for market in &self.markets {
            if market.trim().is_empty() {
                return Err(PolymarketUserWsError::MissingMarket);
            }
        }

        Ok(())
    }

    pub fn accepts_market(&self, market: &str) -> bool {
        self.markets.is_empty() || self.markets.iter().any(|known| known == market)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownPolymarketOrder {
    pub order_id: String,
    pub market: String,
    pub asset_id: String,
}

impl KnownPolymarketOrder {
    pub fn matches_order(&self, order_id: &str, market: &str, asset_id: &str) -> bool {
        self.order_id == order_id && self.market == market && self.asset_id == asset_id
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymarketUserWsEvent {
    pub event_type: PolymarketUserWsEventType,
    pub id: String,
    pub market: String,
    pub asset_id: String,
    pub timestamp_unix_ms: u64,
    pub received_at_unix_ms: u64,
    pub payload: PolymarketUserWsPayload,
}

impl PolymarketUserWsEvent {
    pub fn validate(
        &self,
        subscription: &PolymarketUserWsSubscription,
        policy: PolymarketUserWsPolicy,
    ) -> Result<(), PolymarketUserWsError> {
        subscription.validate()?;
        policy.validate()?;

        if self.id.trim().is_empty() {
            return Err(PolymarketUserWsError::MissingEventId);
        }

        if self.market.trim().is_empty() {
            return Err(PolymarketUserWsError::MissingMarket);
        }

        if self.asset_id.trim().is_empty() {
            return Err(PolymarketUserWsError::MissingAssetId);
        }

        if !subscription.accepts_market(&self.market) {
            return Err(PolymarketUserWsError::UnsubscribedMarket);
        }

        if self.timestamp_unix_ms == 0 || self.received_at_unix_ms == 0 {
            return Err(PolymarketUserWsError::MissingTimestamp);
        }

        if self.timestamp_unix_ms > self.received_at_unix_ms {
            return Err(PolymarketUserWsError::InconsistentTimestamp);
        }

        if self
            .received_at_unix_ms
            .saturating_sub(self.timestamp_unix_ms)
            > policy.max_event_delay_ms
        {
            return Err(PolymarketUserWsError::DelayedEvent);
        }

        self.payload.validate_for(self.event_type)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolymarketUserWsPolicy {
    pub max_event_delay_ms: u64,
    pub reject_duplicate_event: bool,
}

impl PolymarketUserWsPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_event_delay_ms: 500,
        reject_duplicate_event: true,
    };

    pub const fn validate(self) -> Result<(), PolymarketUserWsError> {
        if self.max_event_delay_ms == 0 {
            return Err(PolymarketUserWsError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymarketUserWsCursor {
    pub last_event_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketUserWsEventType {
    Order,
    Trade,
}

impl PolymarketUserWsEventType {
    pub const ORDER: &'static str = "order";
    pub const TRADE: &'static str = "trade";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Order => Self::ORDER,
            Self::Trade => Self::TRADE,
        }
    }
}

impl fmt::Display for PolymarketUserWsEventType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolymarketUserWsPayload {
    Order {
        order_id: String,
        kind: PolymarketUserOrderEventKind,
        side: PolymarketUserSide,
        original_size_scaled: u64,
        size_matched_scaled: u64,
        price_scaled: u64,
        associate_trades: Vec<String>,
    },
    Trade {
        trade_id: String,
        taker_order_id: String,
        maker_order_ids: Vec<String>,
        status: PolymarketTradeStatus,
        side: PolymarketUserSide,
        size_scaled: u64,
        price_scaled: u64,
    },
}

impl PolymarketUserWsPayload {
    pub fn validate_for(
        &self,
        expected: PolymarketUserWsEventType,
    ) -> Result<(), PolymarketUserWsError> {
        match (expected, self) {
            (
                PolymarketUserWsEventType::Order,
                Self::Order {
                    order_id,
                    original_size_scaled,
                    size_matched_scaled,
                    price_scaled,
                    ..
                },
            ) => {
                if order_id.trim().is_empty()
                    || *original_size_scaled == 0
                    || *price_scaled == 0
                    || size_matched_scaled > original_size_scaled
                {
                    return Err(PolymarketUserWsError::InvalidPayload);
                }
                Ok(())
            }
            (
                PolymarketUserWsEventType::Trade,
                Self::Trade {
                    trade_id,
                    taker_order_id,
                    maker_order_ids,
                    size_scaled,
                    price_scaled,
                    ..
                },
            ) => {
                if trade_id.trim().is_empty()
                    || taker_order_id.trim().is_empty()
                    || maker_order_ids
                        .iter()
                        .any(|order_id| order_id.trim().is_empty())
                    || *size_scaled == 0
                    || *price_scaled == 0
                {
                    return Err(PolymarketUserWsError::InvalidPayload);
                }
                Ok(())
            }
            _ => Err(PolymarketUserWsError::EventPayloadMismatch),
        }
    }

    pub fn referenced_order_ids(&self) -> Vec<&str> {
        match self {
            Self::Order { order_id, .. } => vec![order_id.as_str()],
            Self::Trade {
                taker_order_id,
                maker_order_ids,
                ..
            } => {
                let mut ids = vec![taker_order_id.as_str()];
                ids.extend(maker_order_ids.iter().map(String::as_str));
                ids
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketUserOrderEventKind {
    Placement,
    Update,
    Cancellation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketTradeStatus {
    Matched,
    Mined,
    Confirmed,
    Retrying,
    Failed,
}

impl PolymarketTradeStatus {
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Confirmed | Self::Failed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketUserSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketUserWsDecision {
    ApplyKnownOrderUpdate,
    ApplyPartialFill,
    ApplyFullFill,
    MarkTradeConfirmed,
    MarkTradeFailed,
    RevalidateOrdersViaApi,
    DropAndLog,
    Reconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketUserWsObservation {
    Event,
    ConnectionLost,
    InvalidMessage,
    DelayedMessage,
    UnknownOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketUserWsError {
    AuthenticationMissing,
    ClientSideCredentialsBlocked,
    MissingEventId,
    MissingMarket,
    MissingAssetId,
    MissingTimestamp,
    UnsubscribedMarket,
    InvalidPolicy,
    InconsistentTimestamp,
    DelayedEvent,
    DuplicateEvent,
    UnknownOrder,
    InvalidPayload,
    EventPayloadMismatch,
}

impl PolymarketUserWsError {
    pub const fn requires_safe_handling(&self) -> bool {
        true
    }
}

impl fmt::Display for PolymarketUserWsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::AuthenticationMissing => {
                "polymarket user websocket authentication fields are missing"
            }
            Self::ClientSideCredentialsBlocked => {
                "polymarket user websocket credentials are blocked outside server side runtime"
            }
            Self::MissingEventId => "polymarket user websocket event id is missing",
            Self::MissingMarket => "polymarket user websocket market is missing",
            Self::MissingAssetId => "polymarket user websocket asset_id is missing",
            Self::MissingTimestamp => "polymarket user websocket timestamp is missing",
            Self::UnsubscribedMarket => {
                "polymarket user websocket event references unsubscribed market"
            }
            Self::InvalidPolicy => "polymarket user websocket policy is invalid",
            Self::InconsistentTimestamp => "polymarket user websocket timestamp is inconsistent",
            Self::DelayedEvent => "polymarket user websocket event is delayed",
            Self::DuplicateEvent => "polymarket user websocket event is duplicated",
            Self::UnknownOrder => "polymarket user websocket event references unknown order",
            Self::InvalidPayload => "polymarket user websocket payload is invalid",
            Self::EventPayloadMismatch => "polymarket user websocket event payload mismatch",
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for PolymarketUserWsError {}

pub fn decide_polymarket_user_ws_observation(
    observation: PolymarketUserWsObservation,
) -> PolymarketUserWsDecision {
    match observation {
        PolymarketUserWsObservation::Event => PolymarketUserWsDecision::ApplyKnownOrderUpdate,
        PolymarketUserWsObservation::ConnectionLost => PolymarketUserWsDecision::Reconnect,
        PolymarketUserWsObservation::InvalidMessage => PolymarketUserWsDecision::DropAndLog,
        PolymarketUserWsObservation::DelayedMessage | PolymarketUserWsObservation::UnknownOrder => {
            PolymarketUserWsDecision::RevalidateOrdersViaApi
        }
    }
}

pub fn validate_polymarket_user_ws_event(
    subscription: &PolymarketUserWsSubscription,
    event: &PolymarketUserWsEvent,
    policy: PolymarketUserWsPolicy,
    known_orders: &[KnownPolymarketOrder],
    cursor: Option<&PolymarketUserWsCursor>,
) -> Result<PolymarketUserWsDecision, PolymarketUserWsError> {
    event.validate(subscription, policy)?;

    if let Some(cursor) = cursor {
        if policy.reject_duplicate_event && cursor.last_event_id.as_deref() == Some(&event.id) {
            return Ok(PolymarketUserWsDecision::DropAndLog);
        }
    }

    let any_order_known = event.payload.referenced_order_ids().iter().any(|order_id| {
        known_orders
            .iter()
            .any(|known| known.matches_order(order_id, &event.market, &event.asset_id))
    });

    if !any_order_known {
        return Ok(PolymarketUserWsDecision::RevalidateOrdersViaApi);
    }

    Ok(decide_known_polymarket_user_ws_event(&event.payload))
}

fn decide_known_polymarket_user_ws_event(
    payload: &PolymarketUserWsPayload,
) -> PolymarketUserWsDecision {
    match payload {
        PolymarketUserWsPayload::Order {
            kind,
            original_size_scaled,
            size_matched_scaled,
            ..
        } => match kind {
            PolymarketUserOrderEventKind::Placement => {
                PolymarketUserWsDecision::ApplyKnownOrderUpdate
            }
            PolymarketUserOrderEventKind::Cancellation => {
                PolymarketUserWsDecision::RevalidateOrdersViaApi
            }
            PolymarketUserOrderEventKind::Update if size_matched_scaled == original_size_scaled => {
                PolymarketUserWsDecision::ApplyFullFill
            }
            PolymarketUserOrderEventKind::Update if *size_matched_scaled > 0 => {
                PolymarketUserWsDecision::ApplyPartialFill
            }
            PolymarketUserOrderEventKind::Update => PolymarketUserWsDecision::ApplyKnownOrderUpdate,
        },
        PolymarketUserWsPayload::Trade { status, .. } => match status {
            PolymarketTradeStatus::Confirmed => PolymarketUserWsDecision::MarkTradeConfirmed,
            PolymarketTradeStatus::Failed => PolymarketUserWsDecision::MarkTradeFailed,
            PolymarketTradeStatus::Matched
            | PolymarketTradeStatus::Mined
            | PolymarketTradeStatus::Retrying => PolymarketUserWsDecision::RevalidateOrdersViaApi,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subscription() -> PolymarketUserWsSubscription {
        PolymarketUserWsSubscription {
            has_api_key: true,
            has_secret: true,
            has_passphrase: true,
            server_side_only: true,
            markets: vec!["condition_123".to_string()],
        }
    }

    fn known_order() -> KnownPolymarketOrder {
        KnownPolymarketOrder {
            order_id: "0xorder".to_string(),
            market: "condition_123".to_string(),
            asset_id: "token_yes".to_string(),
        }
    }

    fn order_event(kind: PolymarketUserOrderEventKind) -> PolymarketUserWsEvent {
        PolymarketUserWsEvent {
            event_type: PolymarketUserWsEventType::Order,
            id: "event_001".to_string(),
            market: "condition_123".to_string(),
            asset_id: "token_yes".to_string(),
            timestamp_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_025,
            payload: PolymarketUserWsPayload::Order {
                order_id: "0xorder".to_string(),
                kind,
                side: PolymarketUserSide::Sell,
                original_size_scaled: 10_000_000,
                size_matched_scaled: 0,
                price_scaled: 570_000,
                associate_trades: Vec::new(),
            },
        }
    }

    #[test]
    fn accepts_authenticated_user_subscription() {
        let subscription = subscription();

        assert_eq!(subscription.validate(), Ok(()));
        assert_eq!(PolymarketUserWsSubscription::CHANNEL_TYPE, "user");
        assert_eq!(
            POLYMARKET_USER_WS_ENDPOINT,
            "wss://ws-subscriptions-clob.polymarket.com/ws/user"
        );
        assert_eq!(POLYMARKET_USER_WS_PING_INTERVAL_SECONDS, 10);
    }

    #[test]
    fn rejects_missing_authentication() {
        let mut subscription = subscription();
        subscription.has_secret = false;

        assert_eq!(
            subscription.validate(),
            Err(PolymarketUserWsError::AuthenticationMissing)
        );
    }

    #[test]
    fn rejects_client_side_user_channel_credentials() {
        let mut subscription = subscription();
        subscription.server_side_only = false;

        assert_eq!(
            subscription.validate(),
            Err(PolymarketUserWsError::ClientSideCredentialsBlocked)
        );
    }

    #[test]
    fn applies_known_order_placement() {
        let event = order_event(PolymarketUserOrderEventKind::Placement);

        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Ok(PolymarketUserWsDecision::ApplyKnownOrderUpdate)
        );
    }

    #[test]
    fn applies_partial_fill_order_update_for_known_order() {
        let mut event = order_event(PolymarketUserOrderEventKind::Update);
        event.payload = PolymarketUserWsPayload::Order {
            order_id: "0xorder".to_string(),
            kind: PolymarketUserOrderEventKind::Update,
            side: PolymarketUserSide::Sell,
            original_size_scaled: 10_000_000,
            size_matched_scaled: 4_000_000,
            price_scaled: 570_000,
            associate_trades: vec!["trade_001".to_string()],
        };

        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Ok(PolymarketUserWsDecision::ApplyPartialFill)
        );
    }

    #[test]
    fn applies_full_fill_order_update_for_known_order() {
        let mut event = order_event(PolymarketUserOrderEventKind::Update);
        event.payload = PolymarketUserWsPayload::Order {
            order_id: "0xorder".to_string(),
            kind: PolymarketUserOrderEventKind::Update,
            side: PolymarketUserSide::Sell,
            original_size_scaled: 10_000_000,
            size_matched_scaled: 10_000_000,
            price_scaled: 570_000,
            associate_trades: vec!["trade_001".to_string()],
        };

        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Ok(PolymarketUserWsDecision::ApplyFullFill)
        );
    }

    #[test]
    fn applies_confirmed_trade_for_known_order() {
        let event = PolymarketUserWsEvent {
            event_type: PolymarketUserWsEventType::Trade,
            id: "trade_001".to_string(),
            market: "condition_123".to_string(),
            asset_id: "token_yes".to_string(),
            timestamp_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_025,
            payload: PolymarketUserWsPayload::Trade {
                trade_id: "trade_001".to_string(),
                taker_order_id: "0xother".to_string(),
                maker_order_ids: vec!["0xorder".to_string()],
                status: PolymarketTradeStatus::Confirmed,
                side: PolymarketUserSide::Buy,
                size_scaled: 4_000_000,
                price_scaled: 570_000,
            },
        };

        assert!(PolymarketTradeStatus::Confirmed.is_terminal());
        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Ok(PolymarketUserWsDecision::MarkTradeConfirmed)
        );
    }

    #[test]
    fn marks_failed_trade_for_known_order() {
        let event = PolymarketUserWsEvent {
            event_type: PolymarketUserWsEventType::Trade,
            id: "trade_002".to_string(),
            market: "condition_123".to_string(),
            asset_id: "token_yes".to_string(),
            timestamp_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_025,
            payload: PolymarketUserWsPayload::Trade {
                trade_id: "trade_002".to_string(),
                taker_order_id: "0xorder".to_string(),
                maker_order_ids: Vec::new(),
                status: PolymarketTradeStatus::Failed,
                side: PolymarketUserSide::Buy,
                size_scaled: 4_000_000,
                price_scaled: 570_000,
            },
        };

        assert!(PolymarketTradeStatus::Failed.is_terminal());
        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Ok(PolymarketUserWsDecision::MarkTradeFailed)
        );
    }

    #[test]
    fn revalidates_unknown_order() {
        let mut event = order_event(PolymarketUserOrderEventKind::Cancellation);
        event.payload = PolymarketUserWsPayload::Order {
            order_id: "0xunknown".to_string(),
            kind: PolymarketUserOrderEventKind::Cancellation,
            side: PolymarketUserSide::Sell,
            original_size_scaled: 10_000_000,
            size_matched_scaled: 0,
            price_scaled: 570_000,
            associate_trades: Vec::new(),
        };

        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Ok(PolymarketUserWsDecision::RevalidateOrdersViaApi)
        );
    }

    #[test]
    fn drops_duplicate_event() {
        let event = order_event(PolymarketUserOrderEventKind::Placement);
        let cursor = PolymarketUserWsCursor {
            last_event_id: Some("event_001".to_string()),
        };

        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                Some(&cursor),
            ),
            Ok(PolymarketUserWsDecision::DropAndLog)
        );
    }

    #[test]
    fn rejects_delayed_event() {
        let mut event = order_event(PolymarketUserOrderEventKind::Placement);
        event.received_at_unix_ms = event.timestamp_unix_ms + 1_000;

        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Err(PolymarketUserWsError::DelayedEvent)
        );
    }

    #[test]
    fn rejects_invalid_message_payload() {
        let mut event = order_event(PolymarketUserOrderEventKind::Placement);
        event.payload = PolymarketUserWsPayload::Order {
            order_id: String::new(),
            kind: PolymarketUserOrderEventKind::Placement,
            side: PolymarketUserSide::Sell,
            original_size_scaled: 0,
            size_matched_scaled: 0,
            price_scaled: 0,
            associate_trades: Vec::new(),
        };

        assert_eq!(
            validate_polymarket_user_ws_event(
                &subscription(),
                &event,
                PolymarketUserWsPolicy::DEFAULT_SAFE,
                &[known_order()],
                None,
            ),
            Err(PolymarketUserWsError::InvalidPayload)
        );
    }

    #[test]
    fn observation_decisions_are_safe() {
        assert_eq!(
            decide_polymarket_user_ws_observation(PolymarketUserWsObservation::ConnectionLost),
            PolymarketUserWsDecision::Reconnect
        );
        assert_eq!(
            decide_polymarket_user_ws_observation(PolymarketUserWsObservation::InvalidMessage),
            PolymarketUserWsDecision::DropAndLog
        );
        assert_eq!(
            decide_polymarket_user_ws_observation(PolymarketUserWsObservation::DelayedMessage),
            PolymarketUserWsDecision::RevalidateOrdersViaApi
        );
    }

    #[test]
    fn renders_canonical_event_names() {
        assert_eq!(PolymarketUserWsEventType::Order.as_str(), "order");
        assert_eq!(PolymarketUserWsEventType::Trade.to_string(), "trade");
    }
}
