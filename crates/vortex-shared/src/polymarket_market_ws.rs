use crate::polymarket_market_data::PolymarketOrderBookLevel;
use core::fmt;

pub const POLYMARKET_MARKET_WS_ENDPOINT: &str =
    "wss://ws-subscriptions-clob.polymarket.com/ws/market";
pub const POLYMARKET_MARKET_WS_PING_INTERVAL_SECONDS: u8 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymarketMarketWsSubscription {
    pub asset_ids: Vec<String>,
    pub custom_feature_enabled: bool,
    pub initial_dump: bool,
    pub level: u8,
}

impl PolymarketMarketWsSubscription {
    pub const CHANNEL_TYPE: &'static str = "market";

    pub fn validate(&self) -> Result<(), PolymarketMarketWsError> {
        if self.asset_ids.is_empty() {
            return Err(PolymarketMarketWsError::NoAssetsSubscribed);
        }

        if !matches!(self.level, 1..=3) {
            return Err(PolymarketMarketWsError::InvalidSubscriptionLevel);
        }

        for asset_id in &self.asset_ids {
            if asset_id.trim().is_empty() {
                return Err(PolymarketMarketWsError::MissingAssetId);
            }
        }

        Ok(())
    }

    pub fn subscribes_asset(&self, asset_id: &str) -> bool {
        self.asset_ids
            .iter()
            .any(|subscribed| subscribed == asset_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymarketMarketWsEvent {
    pub event_type: PolymarketMarketWsEventType,
    pub market: String,
    pub asset_id: Option<String>,
    pub timestamp_unix_ms: u64,
    pub received_at_unix_ms: u64,
    pub sequence_hint: Option<u64>,
    pub payload: PolymarketMarketWsPayload,
}

impl PolymarketMarketWsEvent {
    pub fn validate(
        &self,
        subscription: &PolymarketMarketWsSubscription,
        policy: PolymarketMarketWsPolicy,
    ) -> Result<(), PolymarketMarketWsError> {
        subscription.validate()?;
        policy.validate()?;

        if self.market.trim().is_empty() {
            return Err(PolymarketMarketWsError::MissingMarket);
        }

        if self.timestamp_unix_ms == 0 || self.received_at_unix_ms == 0 {
            return Err(PolymarketMarketWsError::MissingTimestamp);
        }

        if self.timestamp_unix_ms > self.received_at_unix_ms {
            return Err(PolymarketMarketWsError::InconsistentTimestamp);
        }

        if self
            .received_at_unix_ms
            .saturating_sub(self.timestamp_unix_ms)
            > policy.max_event_delay_ms
        {
            return Err(PolymarketMarketWsError::DelayedEvent);
        }

        if self.event_type.requires_custom_feature() && !subscription.custom_feature_enabled {
            return Err(PolymarketMarketWsError::CustomFeatureRequired {
                event_type: self.event_type,
            });
        }

        if self.event_type.requires_asset_id() {
            let asset_id = self
                .asset_id
                .as_ref()
                .ok_or(PolymarketMarketWsError::MissingAssetId)?;

            if !subscription.subscribes_asset(asset_id) {
                return Err(PolymarketMarketWsError::UnsubscribedAsset);
            }
        }

        self.payload.validate_for(self.event_type)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolymarketMarketWsPolicy {
    pub max_event_delay_ms: u64,
    pub reject_duplicate_sequence: bool,
    pub require_api_revalidation_for_book_changes: bool,
}

impl PolymarketMarketWsPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_event_delay_ms: 500,
        reject_duplicate_sequence: true,
        require_api_revalidation_for_book_changes: true,
    };

    pub const fn validate(self) -> Result<(), PolymarketMarketWsError> {
        if self.max_event_delay_ms == 0 {
            return Err(PolymarketMarketWsError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolymarketMarketWsCursor {
    pub last_sequence_hint: Option<u64>,
    pub last_event_timestamp_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketWsEventType {
    Book,
    PriceChange,
    TickSizeChange,
    LastTradePrice,
    BestBidAsk,
    NewMarket,
    MarketResolved,
}

impl PolymarketMarketWsEventType {
    pub const BOOK: &'static str = "book";
    pub const PRICE_CHANGE: &'static str = "price_change";
    pub const TICK_SIZE_CHANGE: &'static str = "tick_size_change";
    pub const LAST_TRADE_PRICE: &'static str = "last_trade_price";
    pub const BEST_BID_ASK: &'static str = "best_bid_ask";
    pub const NEW_MARKET: &'static str = "new_market";
    pub const MARKET_RESOLVED: &'static str = "market_resolved";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Book => Self::BOOK,
            Self::PriceChange => Self::PRICE_CHANGE,
            Self::TickSizeChange => Self::TICK_SIZE_CHANGE,
            Self::LastTradePrice => Self::LAST_TRADE_PRICE,
            Self::BestBidAsk => Self::BEST_BID_ASK,
            Self::NewMarket => Self::NEW_MARKET,
            Self::MarketResolved => Self::MARKET_RESOLVED,
        }
    }

    pub const fn requires_custom_feature(self) -> bool {
        matches!(
            self,
            Self::BestBidAsk | Self::NewMarket | Self::MarketResolved
        )
    }

    pub const fn requires_asset_id(self) -> bool {
        !matches!(self, Self::NewMarket | Self::MarketResolved)
    }
}

impl fmt::Display for PolymarketMarketWsEventType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolymarketMarketWsPayload {
    Book {
        bids: Vec<PolymarketOrderBookLevel>,
        asks: Vec<PolymarketOrderBookLevel>,
        hash: String,
    },
    PriceChange {
        changes: Vec<PolymarketPriceChange>,
    },
    TickSizeChange {
        old_tick_size_scaled: u64,
        new_tick_size_scaled: u64,
    },
    LastTradePrice {
        price_scaled: u64,
        size_scaled: u64,
        side: PolymarketMarketSide,
        fee_rate_bps: Option<u16>,
    },
    BestBidAsk {
        best_bid_scaled: u64,
        best_ask_scaled: u64,
        spread_scaled: u64,
    },
    NewMarket {
        market_id: String,
        asset_ids: Vec<String>,
    },
    MarketResolved {
        market_id: String,
        asset_ids: Vec<String>,
        winning_asset_id: String,
    },
}

impl PolymarketMarketWsPayload {
    pub fn validate_for(
        &self,
        expected: PolymarketMarketWsEventType,
    ) -> Result<(), PolymarketMarketWsError> {
        match (expected, self) {
            (PolymarketMarketWsEventType::Book, Self::Book { bids, asks, hash }) => {
                if bids.is_empty() || asks.is_empty() || hash.trim().is_empty() {
                    return Err(PolymarketMarketWsError::InvalidPayload);
                }
                Ok(())
            }
            (PolymarketMarketWsEventType::PriceChange, Self::PriceChange { changes }) => {
                if changes.is_empty() || changes.iter().any(|change| !change.is_valid()) {
                    return Err(PolymarketMarketWsError::InvalidPayload);
                }
                Ok(())
            }
            (
                PolymarketMarketWsEventType::TickSizeChange,
                Self::TickSizeChange {
                    old_tick_size_scaled,
                    new_tick_size_scaled,
                },
            ) => {
                if *old_tick_size_scaled == 0 || *new_tick_size_scaled == 0 {
                    return Err(PolymarketMarketWsError::InvalidPayload);
                }
                Ok(())
            }
            (
                PolymarketMarketWsEventType::LastTradePrice,
                Self::LastTradePrice {
                    price_scaled,
                    size_scaled,
                    ..
                },
            ) => {
                if *price_scaled == 0 || *size_scaled == 0 {
                    return Err(PolymarketMarketWsError::InvalidPayload);
                }
                Ok(())
            }
            (
                PolymarketMarketWsEventType::BestBidAsk,
                Self::BestBidAsk {
                    best_bid_scaled,
                    best_ask_scaled,
                    spread_scaled,
                },
            ) => {
                if *best_bid_scaled == 0 || *best_ask_scaled == 0 || *spread_scaled == 0 {
                    return Err(PolymarketMarketWsError::InvalidPayload);
                }
                Ok(())
            }
            (
                PolymarketMarketWsEventType::NewMarket,
                Self::NewMarket {
                    market_id,
                    asset_ids,
                },
            ) => validate_market_lifecycle_payload(market_id, asset_ids),
            (
                PolymarketMarketWsEventType::MarketResolved,
                Self::MarketResolved {
                    market_id,
                    asset_ids,
                    winning_asset_id,
                },
            ) => {
                validate_market_lifecycle_payload(market_id, asset_ids)?;
                if winning_asset_id.trim().is_empty() {
                    return Err(PolymarketMarketWsError::InvalidPayload);
                }
                Ok(())
            }
            _ => Err(PolymarketMarketWsError::EventPayloadMismatch),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolymarketPriceChange {
    pub price_scaled: u64,
    pub size_scaled: u64,
    pub side: PolymarketMarketSide,
    pub best_bid_scaled: Option<u64>,
    pub best_ask_scaled: Option<u64>,
}

impl PolymarketPriceChange {
    pub const fn is_valid(self) -> bool {
        self.price_scaled > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketWsDecision {
    ApplyAsSignalOnly,
    DropAndLog,
    Reconnect,
    RevalidateViaApi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketWsObservation {
    Event,
    ConnectionLost,
    InvalidMessage,
    DelayedMessage,
    PacketGap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketWsError {
    NoAssetsSubscribed,
    MissingAssetId,
    MissingMarket,
    MissingTimestamp,
    InvalidSubscriptionLevel,
    InvalidPolicy,
    InconsistentTimestamp,
    DelayedEvent,
    DuplicateEvent,
    PacketLossSuspected,
    CustomFeatureRequired {
        event_type: PolymarketMarketWsEventType,
    },
    UnsubscribedAsset,
    InvalidPayload,
    EventPayloadMismatch,
}

impl PolymarketMarketWsError {
    pub const fn requires_safe_handling(&self) -> bool {
        true
    }
}

impl fmt::Display for PolymarketMarketWsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAssetsSubscribed => {
                formatter.write_str("polymarket market websocket has no assets subscribed")
            }
            Self::MissingAssetId => {
                formatter.write_str("polymarket market websocket asset_id is missing")
            }
            Self::MissingMarket => {
                formatter.write_str("polymarket market websocket market is missing")
            }
            Self::MissingTimestamp => {
                formatter.write_str("polymarket market websocket timestamp is missing")
            }
            Self::InvalidSubscriptionLevel => {
                formatter.write_str("polymarket market websocket subscription level is invalid")
            }
            Self::InvalidPolicy => {
                formatter.write_str("polymarket market websocket policy is invalid")
            }
            Self::InconsistentTimestamp => {
                formatter.write_str("polymarket market websocket timestamp is inconsistent")
            }
            Self::DelayedEvent => {
                formatter.write_str("polymarket market websocket event is delayed")
            }
            Self::DuplicateEvent => {
                formatter.write_str("polymarket market websocket event is duplicated")
            }
            Self::PacketLossSuspected => {
                formatter.write_str("polymarket market websocket packet loss is suspected")
            }
            Self::CustomFeatureRequired { event_type } => {
                write!(formatter, "polymarket market websocket event {event_type} requires custom_feature_enabled")
            }
            Self::UnsubscribedAsset => formatter
                .write_str("polymarket market websocket event references unsubscribed asset"),
            Self::InvalidPayload => {
                formatter.write_str("polymarket market websocket payload is invalid")
            }
            Self::EventPayloadMismatch => {
                formatter.write_str("polymarket market websocket event payload mismatch")
            }
        }
    }
}

impl core::error::Error for PolymarketMarketWsError {}

pub fn decide_polymarket_market_ws_observation(
    observation: PolymarketMarketWsObservation,
) -> PolymarketMarketWsDecision {
    match observation {
        PolymarketMarketWsObservation::Event => PolymarketMarketWsDecision::ApplyAsSignalOnly,
        PolymarketMarketWsObservation::ConnectionLost => PolymarketMarketWsDecision::Reconnect,
        PolymarketMarketWsObservation::InvalidMessage => PolymarketMarketWsDecision::DropAndLog,
        PolymarketMarketWsObservation::DelayedMessage
        | PolymarketMarketWsObservation::PacketGap => PolymarketMarketWsDecision::RevalidateViaApi,
    }
}

pub fn validate_polymarket_market_ws_event(
    subscription: &PolymarketMarketWsSubscription,
    event: &PolymarketMarketWsEvent,
    policy: PolymarketMarketWsPolicy,
    cursor: Option<PolymarketMarketWsCursor>,
) -> Result<PolymarketMarketWsDecision, PolymarketMarketWsError> {
    event.validate(subscription, policy)?;

    if let Some(cursor) = cursor {
        if policy.reject_duplicate_sequence
            && event.sequence_hint.is_some()
            && event.sequence_hint == cursor.last_sequence_hint
        {
            return Err(PolymarketMarketWsError::DuplicateEvent);
        }

        if event.timestamp_unix_ms < cursor.last_event_timestamp_unix_ms {
            return Err(PolymarketMarketWsError::PacketLossSuspected);
        }
    }

    if policy.require_api_revalidation_for_book_changes
        && matches!(
            event.event_type,
            PolymarketMarketWsEventType::Book
                | PolymarketMarketWsEventType::PriceChange
                | PolymarketMarketWsEventType::TickSizeChange
                | PolymarketMarketWsEventType::MarketResolved
        )
    {
        return Ok(PolymarketMarketWsDecision::RevalidateViaApi);
    }

    Ok(PolymarketMarketWsDecision::ApplyAsSignalOnly)
}

fn validate_market_lifecycle_payload(
    market_id: &str,
    asset_ids: &[String],
) -> Result<(), PolymarketMarketWsError> {
    if market_id.trim().is_empty() || asset_ids.is_empty() {
        return Err(PolymarketMarketWsError::InvalidPayload);
    }

    if asset_ids.iter().any(|asset_id| asset_id.trim().is_empty()) {
        return Err(PolymarketMarketWsError::InvalidPayload);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subscription(custom_feature_enabled: bool) -> PolymarketMarketWsSubscription {
        PolymarketMarketWsSubscription {
            asset_ids: vec!["token_yes".to_string(), "token_no".to_string()],
            custom_feature_enabled,
            initial_dump: true,
            level: 2,
        }
    }

    fn book_event() -> PolymarketMarketWsEvent {
        PolymarketMarketWsEvent {
            event_type: PolymarketMarketWsEventType::Book,
            market: "condition_123".to_string(),
            asset_id: Some("token_yes".to_string()),
            timestamp_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_025,
            sequence_hint: Some(10),
            payload: PolymarketMarketWsPayload::Book {
                bids: vec![PolymarketOrderBookLevel {
                    price_scaled: 450_000,
                    size_scaled: 10_000_000,
                }],
                asks: vec![PolymarketOrderBookLevel {
                    price_scaled: 460_000,
                    size_scaled: 12_000_000,
                }],
                hash: "book_hash".to_string(),
            },
        }
    }

    #[test]
    fn accepts_market_subscription() {
        let subscription = subscription(true);

        assert_eq!(subscription.validate(), Ok(()));
        assert_eq!(PolymarketMarketWsSubscription::CHANNEL_TYPE, "market");
        assert_eq!(
            POLYMARKET_MARKET_WS_ENDPOINT,
            "wss://ws-subscriptions-clob.polymarket.com/ws/market"
        );
        assert_eq!(POLYMARKET_MARKET_WS_PING_INTERVAL_SECONDS, 10);
    }

    #[test]
    fn revalidates_book_event_via_api() {
        let event = book_event();

        assert_eq!(
            validate_polymarket_market_ws_event(
                &subscription(false),
                &event,
                PolymarketMarketWsPolicy::DEFAULT_SAFE,
                None,
            ),
            Ok(PolymarketMarketWsDecision::RevalidateViaApi)
        );
    }

    #[test]
    fn applies_last_trade_price_as_signal_only() {
        let event = PolymarketMarketWsEvent {
            event_type: PolymarketMarketWsEventType::LastTradePrice,
            market: "condition_123".to_string(),
            asset_id: Some("token_yes".to_string()),
            timestamp_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_025,
            sequence_hint: Some(11),
            payload: PolymarketMarketWsPayload::LastTradePrice {
                price_scaled: 455_000,
                size_scaled: 5_000_000,
                side: PolymarketMarketSide::Buy,
                fee_rate_bps: Some(0),
            },
        };

        assert_eq!(
            validate_polymarket_market_ws_event(
                &subscription(false),
                &event,
                PolymarketMarketWsPolicy::DEFAULT_SAFE,
                None,
            ),
            Ok(PolymarketMarketWsDecision::ApplyAsSignalOnly)
        );
    }

    #[test]
    fn rejects_custom_feature_event_without_flag() {
        let event = PolymarketMarketWsEvent {
            event_type: PolymarketMarketWsEventType::BestBidAsk,
            market: "condition_123".to_string(),
            asset_id: Some("token_yes".to_string()),
            timestamp_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_025,
            sequence_hint: Some(12),
            payload: PolymarketMarketWsPayload::BestBidAsk {
                best_bid_scaled: 450_000,
                best_ask_scaled: 460_000,
                spread_scaled: 10_000,
            },
        };

        assert_eq!(
            validate_polymarket_market_ws_event(
                &subscription(false),
                &event,
                PolymarketMarketWsPolicy::DEFAULT_SAFE,
                None,
            ),
            Err(PolymarketMarketWsError::CustomFeatureRequired {
                event_type: PolymarketMarketWsEventType::BestBidAsk,
            })
        );
    }

    #[test]
    fn rejects_delayed_event() {
        let mut event = book_event();
        event.received_at_unix_ms = event.timestamp_unix_ms + 1_000;

        assert_eq!(
            validate_polymarket_market_ws_event(
                &subscription(false),
                &event,
                PolymarketMarketWsPolicy::DEFAULT_SAFE,
                None,
            ),
            Err(PolymarketMarketWsError::DelayedEvent)
        );
    }

    #[test]
    fn rejects_duplicate_event() {
        let event = book_event();
        let cursor = PolymarketMarketWsCursor {
            last_sequence_hint: event.sequence_hint,
            last_event_timestamp_unix_ms: event.timestamp_unix_ms,
        };

        assert_eq!(
            validate_polymarket_market_ws_event(
                &subscription(false),
                &event,
                PolymarketMarketWsPolicy::DEFAULT_SAFE,
                Some(cursor),
            ),
            Err(PolymarketMarketWsError::DuplicateEvent)
        );
    }

    #[test]
    fn rejects_unsubscribed_asset() {
        let mut event = book_event();
        event.asset_id = Some("unknown_token".to_string());

        assert_eq!(
            validate_polymarket_market_ws_event(
                &subscription(false),
                &event,
                PolymarketMarketWsPolicy::DEFAULT_SAFE,
                None,
            ),
            Err(PolymarketMarketWsError::UnsubscribedAsset)
        );
    }

    #[test]
    fn rejects_invalid_message_payload() {
        let mut event = book_event();
        event.payload = PolymarketMarketWsPayload::Book {
            bids: Vec::new(),
            asks: Vec::new(),
            hash: String::new(),
        };

        assert_eq!(
            validate_polymarket_market_ws_event(
                &subscription(false),
                &event,
                PolymarketMarketWsPolicy::DEFAULT_SAFE,
                None,
            ),
            Err(PolymarketMarketWsError::InvalidPayload)
        );
    }

    #[test]
    fn observation_decisions_are_safe() {
        assert_eq!(
            decide_polymarket_market_ws_observation(PolymarketMarketWsObservation::ConnectionLost),
            PolymarketMarketWsDecision::Reconnect
        );
        assert_eq!(
            decide_polymarket_market_ws_observation(PolymarketMarketWsObservation::InvalidMessage),
            PolymarketMarketWsDecision::DropAndLog
        );
        assert_eq!(
            decide_polymarket_market_ws_observation(PolymarketMarketWsObservation::PacketGap),
            PolymarketMarketWsDecision::RevalidateViaApi
        );
    }

    #[test]
    fn renders_canonical_event_names() {
        assert_eq!(PolymarketMarketWsEventType::Book.as_str(), "book");
        assert_eq!(
            PolymarketMarketWsEventType::PriceChange.to_string(),
            "price_change"
        );
        assert_eq!(
            PolymarketMarketWsEventType::TickSizeChange.as_str(),
            "tick_size_change"
        );
        assert_eq!(
            PolymarketMarketWsEventType::LastTradePrice.to_string(),
            "last_trade_price"
        );
        assert_eq!(
            PolymarketMarketWsEventType::BestBidAsk.as_str(),
            "best_bid_ask"
        );
        assert_eq!(
            PolymarketMarketWsEventType::MarketResolved.to_string(),
            "market_resolved"
        );
    }
}
