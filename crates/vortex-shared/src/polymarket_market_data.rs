use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymarketReadOnlyMarketSnapshot {
    pub market_id: String,
    pub condition_id: String,
    pub token_id: String,
    pub active: bool,
    pub closed: bool,
    pub enable_order_book: bool,
    pub accepting_orders: bool,
    pub order_book: Option<PolymarketOrderBookSnapshot>,
    pub tick_size_scaled: Option<u64>,
    pub fee_rate_bps: Option<u16>,
}

impl PolymarketReadOnlyMarketSnapshot {
    pub fn validate_for_ready(&self) -> Result<(), PolymarketMarketDataError> {
        if self.market_id.trim().is_empty() {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::MarketId,
            });
        }

        if self.condition_id.trim().is_empty() {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::ConditionId,
            });
        }

        if self.token_id.trim().is_empty() {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::TokenId,
            });
        }

        if !self.active || self.closed || !self.enable_order_book || !self.accepting_orders {
            return Err(PolymarketMarketDataError::MarketNotTradableReadOnly);
        }

        let order_book =
            self.order_book
                .as_ref()
                .ok_or(PolymarketMarketDataError::PartialResponse {
                    field: PolymarketMarketDataField::OrderBook,
                })?;

        order_book.validate(&self.condition_id, &self.token_id)?;

        match self.tick_size_scaled {
            Some(tick_size_scaled) if tick_size_scaled > 0 => {}
            _ => {
                return Err(PolymarketMarketDataError::PartialResponse {
                    field: PolymarketMarketDataField::TickSize,
                });
            }
        }

        if order_book.tick_size_scaled != self.tick_size_scaled.unwrap_or_default() {
            return Err(PolymarketMarketDataError::CrossValidationFailed {
                field: PolymarketMarketDataField::TickSize,
            });
        }

        if self.fee_rate_bps.is_none() {
            return Err(PolymarketMarketDataError::PartialResponse {
                field: PolymarketMarketDataField::FeeRateBps,
            });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymarketOrderBookSnapshot {
    pub market: String,
    pub asset_id: String,
    pub timestamp_unix_ms: u64,
    pub hash: String,
    pub bids: Vec<PolymarketOrderBookLevel>,
    pub asks: Vec<PolymarketOrderBookLevel>,
    pub min_order_size_scaled: u64,
    pub tick_size_scaled: u64,
    pub neg_risk: bool,
    pub last_trade_price_scaled: u64,
}

impl PolymarketOrderBookSnapshot {
    pub fn validate(
        &self,
        expected_condition_id: &str,
        expected_token_id: &str,
    ) -> Result<(), PolymarketMarketDataError> {
        if self.market.trim().is_empty() || self.market != expected_condition_id {
            return Err(PolymarketMarketDataError::CrossValidationFailed {
                field: PolymarketMarketDataField::ConditionId,
            });
        }

        if self.asset_id.trim().is_empty() || self.asset_id != expected_token_id {
            return Err(PolymarketMarketDataError::CrossValidationFailed {
                field: PolymarketMarketDataField::TokenId,
            });
        }

        if self.timestamp_unix_ms == 0 {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::Timestamp,
            });
        }

        if self.hash.trim().is_empty() {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::OrderBookHash,
            });
        }

        if self.min_order_size_scaled == 0 {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::MinOrderSize,
            });
        }

        if self.tick_size_scaled == 0 {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::TickSize,
            });
        }

        if self.last_trade_price_scaled == 0 {
            return Err(PolymarketMarketDataError::MissingField {
                field: PolymarketMarketDataField::LastTradePrice,
            });
        }

        validate_book_side(&self.bids, PolymarketOrderBookSide::Bid)?;
        validate_book_side(&self.asks, PolymarketOrderBookSide::Ask)?;

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolymarketOrderBookLevel {
    pub price_scaled: u64,
    pub size_scaled: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketOrderBookSide {
    Bid,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketDataReadiness {
    Ready,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketDataField {
    MarketId,
    ConditionId,
    TokenId,
    OrderBook,
    OrderBookHash,
    Timestamp,
    MinOrderSize,
    TickSize,
    FeeRateBps,
    LastTradePrice,
    BookLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketMarketDataError {
    MarketNotFound,
    MarketNotTradableReadOnly,
    ApiUnavailable,
    PartialResponse { field: PolymarketMarketDataField },
    MissingField { field: PolymarketMarketDataField },
    CrossValidationFailed { field: PolymarketMarketDataField },
    InvalidOrderBookLevel { side: PolymarketOrderBookSide },
}

impl PolymarketMarketDataError {
    pub const fn blocks_ready(&self) -> bool {
        true
    }
}

impl fmt::Display for PolymarketMarketDataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MarketNotFound => formatter.write_str("polymarket market was not found"),
            Self::MarketNotTradableReadOnly => {
                formatter.write_str("polymarket market is not tradable in read-only snapshot")
            }
            Self::ApiUnavailable => {
                formatter.write_str("polymarket market data API is unavailable")
            }
            Self::PartialResponse { field } => {
                write!(
                    formatter,
                    "polymarket market data response is missing {field:?}"
                )
            }
            Self::MissingField { field } => {
                write!(
                    formatter,
                    "polymarket market data field {field:?} is missing"
                )
            }
            Self::CrossValidationFailed { field } => {
                write!(
                    formatter,
                    "polymarket market data cross validation failed for {field:?}"
                )
            }
            Self::InvalidOrderBookLevel { side } => {
                write!(formatter, "polymarket order book {side:?} level is invalid")
            }
        }
    }
}

impl core::error::Error for PolymarketMarketDataError {}

pub fn ensure_polymarket_market_data_ready(
    snapshot: Option<&PolymarketReadOnlyMarketSnapshot>,
    api_available: bool,
) -> Result<PolymarketMarketDataReadiness, PolymarketMarketDataError> {
    if !api_available {
        return Err(PolymarketMarketDataError::ApiUnavailable);
    }

    let snapshot = snapshot.ok_or(PolymarketMarketDataError::MarketNotFound)?;
    snapshot.validate_for_ready()?;

    Ok(PolymarketMarketDataReadiness::Ready)
}

fn validate_book_side(
    levels: &[PolymarketOrderBookLevel],
    side: PolymarketOrderBookSide,
) -> Result<(), PolymarketMarketDataError> {
    if levels.is_empty() {
        return Err(PolymarketMarketDataError::PartialResponse {
            field: PolymarketMarketDataField::BookLevel,
        });
    }

    for level in levels {
        if level.price_scaled == 0 || level.size_scaled == 0 {
            return Err(PolymarketMarketDataError::InvalidOrderBookLevel { side });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order_book() -> PolymarketOrderBookSnapshot {
        PolymarketOrderBookSnapshot {
            market: "condition_123".to_string(),
            asset_id: "token_123".to_string(),
            timestamp_unix_ms: 1_776_000_000_000,
            hash: "book_hash".to_string(),
            bids: vec![PolymarketOrderBookLevel {
                price_scaled: 450_000,
                size_scaled: 10_000_000,
            }],
            asks: vec![PolymarketOrderBookLevel {
                price_scaled: 460_000,
                size_scaled: 15_000_000,
            }],
            min_order_size_scaled: 1_000_000,
            tick_size_scaled: 10_000,
            neg_risk: false,
            last_trade_price_scaled: 455_000,
        }
    }

    fn valid_snapshot() -> PolymarketReadOnlyMarketSnapshot {
        PolymarketReadOnlyMarketSnapshot {
            market_id: "123".to_string(),
            condition_id: "condition_123".to_string(),
            token_id: "token_123".to_string(),
            active: true,
            closed: false,
            enable_order_book: true,
            accepting_orders: true,
            order_book: Some(order_book()),
            tick_size_scaled: Some(10_000),
            fee_rate_bps: Some(0),
        }
    }

    #[test]
    fn accepts_complete_read_only_market_snapshot() {
        let snapshot = valid_snapshot();

        assert_eq!(
            ensure_polymarket_market_data_ready(Some(&snapshot), true),
            Ok(PolymarketMarketDataReadiness::Ready)
        );
    }

    #[test]
    fn rejects_missing_market() {
        assert_eq!(
            ensure_polymarket_market_data_ready(None, true),
            Err(PolymarketMarketDataError::MarketNotFound)
        );
    }

    #[test]
    fn rejects_closed_market() {
        let mut snapshot = valid_snapshot();
        snapshot.closed = true;

        let error = ensure_polymarket_market_data_ready(Some(&snapshot), true).unwrap_err();

        assert_eq!(error, PolymarketMarketDataError::MarketNotTradableReadOnly);
        assert!(error.blocks_ready());
    }

    #[test]
    fn rejects_market_without_order_book_enabled() {
        let mut snapshot = valid_snapshot();
        snapshot.enable_order_book = false;

        assert_eq!(
            ensure_polymarket_market_data_ready(Some(&snapshot), true),
            Err(PolymarketMarketDataError::MarketNotTradableReadOnly)
        );
    }

    #[test]
    fn rejects_partial_response_without_order_book() {
        let mut snapshot = valid_snapshot();
        snapshot.order_book = None;

        assert_eq!(
            ensure_polymarket_market_data_ready(Some(&snapshot), true),
            Err(PolymarketMarketDataError::PartialResponse {
                field: PolymarketMarketDataField::OrderBook,
            })
        );
    }

    #[test]
    fn rejects_partial_response_without_tick_size() {
        let mut snapshot = valid_snapshot();
        snapshot.tick_size_scaled = None;

        assert_eq!(
            snapshot.validate_for_ready(),
            Err(PolymarketMarketDataError::PartialResponse {
                field: PolymarketMarketDataField::TickSize,
            })
        );
    }

    #[test]
    fn rejects_partial_response_without_fee_rate() {
        let mut snapshot = valid_snapshot();
        snapshot.fee_rate_bps = None;

        assert_eq!(
            snapshot.validate_for_ready(),
            Err(PolymarketMarketDataError::PartialResponse {
                field: PolymarketMarketDataField::FeeRateBps,
            })
        );
    }

    #[test]
    fn rejects_unavailable_api() {
        let snapshot = valid_snapshot();

        assert_eq!(
            ensure_polymarket_market_data_ready(Some(&snapshot), false),
            Err(PolymarketMarketDataError::ApiUnavailable)
        );
    }

    #[test]
    fn rejects_cross_validation_mismatch_between_market_and_order_book() {
        let mut snapshot = valid_snapshot();
        let mut book = order_book();
        book.asset_id = "other_token".to_string();
        snapshot.order_book = Some(book);

        assert_eq!(
            snapshot.validate_for_ready(),
            Err(PolymarketMarketDataError::CrossValidationFailed {
                field: PolymarketMarketDataField::TokenId,
            })
        );
    }

    #[test]
    fn rejects_invalid_order_book_level() {
        let mut book = order_book();
        book.bids[0].price_scaled = 0;

        assert_eq!(
            book.validate("condition_123", "token_123"),
            Err(PolymarketMarketDataError::InvalidOrderBookLevel {
                side: PolymarketOrderBookSide::Bid,
            })
        );
    }
}
