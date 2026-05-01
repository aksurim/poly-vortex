use crate::market_data_normalization::NormalizedMarketData;
use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotMarketDataSubscription {
    pub bot_id: String,
    pub symbols: Vec<String>,
    pub queue_capacity: u16,
    pub disconnected: bool,
}

impl BotMarketDataSubscription {
    pub fn validate(&self) -> Result<(), MarketDataBroadcastError> {
        if self.bot_id.trim().is_empty() {
            return Err(MarketDataBroadcastError::MissingBotId);
        }

        if self.symbols.is_empty() {
            return Err(MarketDataBroadcastError::NoSymbolsSubscribed);
        }

        if self.queue_capacity == 0 {
            return Err(MarketDataBroadcastError::InvalidQueueCapacity);
        }

        for symbol in &self.symbols {
            if symbol.trim().is_empty() || *symbol != symbol.to_ascii_lowercase() {
                return Err(MarketDataBroadcastError::InvalidSymbol);
            }
        }

        Ok(())
    }

    pub fn accepts_symbol(&self, symbol: &str) -> bool {
        self.symbols.iter().any(|subscribed| subscribed == symbol)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketDataBroadcastPlan {
    pub subscriptions: Vec<BotMarketDataSubscription>,
}

impl MarketDataBroadcastPlan {
    pub fn validate(&self) -> Result<(), MarketDataBroadcastError> {
        if self.subscriptions.is_empty() {
            return Err(MarketDataBroadcastError::NoSubscribers);
        }

        for subscription in &self.subscriptions {
            subscription.validate()?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotQueueState {
    pub queued_messages: u16,
    pub capacity: u16,
    pub disconnected: bool,
}

impl BotQueueState {
    pub const fn validate(self) -> Result<(), MarketDataBroadcastError> {
        if self.capacity == 0 {
            return Err(MarketDataBroadcastError::QueueStateInvalid);
        }

        if self.queued_messages > self.capacity {
            return Err(MarketDataBroadcastError::QueueStateInvalid);
        }

        Ok(())
    }

    pub const fn is_full(self) -> bool {
        self.queued_messages >= self.capacity
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotBroadcastTarget {
    pub bot_id: String,
    pub action: MarketDataBroadcastAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketDataBroadcastAction {
    Enqueue,
    SkipDisconnected,
    ApplyBackpressure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketDataBroadcastDecision {
    pub targets: Vec<BotBroadcastTarget>,
}

impl MarketDataBroadcastDecision {
    pub fn contains_action(&self, action: MarketDataBroadcastAction) -> bool {
        self.targets.iter().any(|target| target.action == action)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketDataBroadcastError {
    NoSubscribers,
    MissingBotId,
    NoSymbolsSubscribed,
    InvalidSymbol,
    InvalidQueueCapacity,
    QueueStateMissing,
    QueueStateInvalid,
    MarketDataInvalid,
}

impl fmt::Display for MarketDataBroadcastError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NoSubscribers => "market data broadcast requires at least one subscriber",
            Self::MissingBotId => "market data broadcast subscription is missing bot_id",
            Self::NoSymbolsSubscribed => {
                "market data broadcast subscription has no symbols subscribed"
            }
            Self::InvalidSymbol => "market data broadcast subscription symbol is invalid",
            Self::InvalidQueueCapacity => {
                "market data broadcast subscription queue capacity is invalid"
            }
            Self::QueueStateMissing => "market data broadcast queue state is missing",
            Self::QueueStateInvalid => "market data broadcast queue state is invalid",
            Self::MarketDataInvalid => "market data broadcast received invalid market data",
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for MarketDataBroadcastError {}

pub fn plan_market_data_broadcast(
    plan: &MarketDataBroadcastPlan,
    data: &NormalizedMarketData,
    queue_states: &[(String, BotQueueState)],
) -> Result<MarketDataBroadcastDecision, MarketDataBroadcastError> {
    plan.validate()?;

    if data.validate().is_err() {
        return Err(MarketDataBroadcastError::MarketDataInvalid);
    }

    let mut targets = Vec::new();

    for subscription in &plan.subscriptions {
        if !subscription.accepts_symbol(&data.symbol) {
            continue;
        }

        let queue_state = queue_states
            .iter()
            .find(|(bot_id, _)| bot_id == &subscription.bot_id)
            .map(|(_, state)| *state)
            .ok_or(MarketDataBroadcastError::QueueStateMissing)?;

        queue_state.validate()?;

        let action = if subscription.disconnected || queue_state.disconnected {
            MarketDataBroadcastAction::SkipDisconnected
        } else if queue_state.is_full() {
            MarketDataBroadcastAction::ApplyBackpressure
        } else {
            MarketDataBroadcastAction::Enqueue
        };

        targets.push(BotBroadcastTarget {
            bot_id: subscription.bot_id.clone(),
            action,
        });
    }

    Ok(MarketDataBroadcastDecision { targets })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market_data_normalization::{
        MarketDataSource, MarketSide, NormalizedMarketData, NormalizedMarketDataKind,
    };

    fn market_data(symbol: &str) -> NormalizedMarketData {
        NormalizedMarketData {
            source: MarketDataSource::BinanceWebSocket,
            kind: NormalizedMarketDataKind::Trade,
            symbol: symbol.to_string(),
            event_time_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_010,
            price_scaled: 64_500_000_000,
            volume_scaled: 25_000_000,
            side: MarketSide::Buy,
            sequence: Some(42),
        }
    }

    fn subscription(bot_id: &str, symbol: &str) -> BotMarketDataSubscription {
        BotMarketDataSubscription {
            bot_id: bot_id.to_string(),
            symbols: vec![symbol.to_string()],
            queue_capacity: 2,
            disconnected: false,
        }
    }

    #[test]
    fn enqueues_market_data_for_matching_subscribers() {
        let plan = MarketDataBroadcastPlan {
            subscriptions: vec![
                subscription("bot_001", "btcusdt"),
                subscription("bot_002", "ethusdt"),
            ],
        };
        let queue_states = [
            (
                "bot_001".to_string(),
                BotQueueState {
                    queued_messages: 0,
                    capacity: 2,
                    disconnected: false,
                },
            ),
            (
                "bot_002".to_string(),
                BotQueueState {
                    queued_messages: 0,
                    capacity: 2,
                    disconnected: false,
                },
            ),
        ];

        let decision =
            plan_market_data_broadcast(&plan, &market_data("btcusdt"), &queue_states).unwrap();

        assert_eq!(
            decision.targets,
            vec![BotBroadcastTarget {
                bot_id: "bot_001".to_string(),
                action: MarketDataBroadcastAction::Enqueue,
            }]
        );
    }

    #[test]
    fn applies_backpressure_for_full_bot_queue_without_affecting_other_bots() {
        let plan = MarketDataBroadcastPlan {
            subscriptions: vec![
                subscription("bot_fast", "btcusdt"),
                subscription("bot_slow", "btcusdt"),
            ],
        };
        let queue_states = [
            (
                "bot_fast".to_string(),
                BotQueueState {
                    queued_messages: 0,
                    capacity: 2,
                    disconnected: false,
                },
            ),
            (
                "bot_slow".to_string(),
                BotQueueState {
                    queued_messages: 2,
                    capacity: 2,
                    disconnected: false,
                },
            ),
        ];

        let decision =
            plan_market_data_broadcast(&plan, &market_data("btcusdt"), &queue_states).unwrap();

        assert!(decision.contains_action(MarketDataBroadcastAction::Enqueue));
        assert!(decision.contains_action(MarketDataBroadcastAction::ApplyBackpressure));
        assert_eq!(decision.targets.len(), 2);
    }

    #[test]
    fn skips_disconnected_bot_without_affecting_connected_bot() {
        let mut disconnected = subscription("bot_down", "btcusdt");
        disconnected.disconnected = true;
        let plan = MarketDataBroadcastPlan {
            subscriptions: vec![subscription("bot_up", "btcusdt"), disconnected],
        };
        let queue_states = [
            (
                "bot_up".to_string(),
                BotQueueState {
                    queued_messages: 0,
                    capacity: 2,
                    disconnected: false,
                },
            ),
            (
                "bot_down".to_string(),
                BotQueueState {
                    queued_messages: 0,
                    capacity: 2,
                    disconnected: false,
                },
            ),
        ];

        let decision =
            plan_market_data_broadcast(&plan, &market_data("btcusdt"), &queue_states).unwrap();

        assert_eq!(
            decision.targets,
            vec![
                BotBroadcastTarget {
                    bot_id: "bot_up".to_string(),
                    action: MarketDataBroadcastAction::Enqueue,
                },
                BotBroadcastTarget {
                    bot_id: "bot_down".to_string(),
                    action: MarketDataBroadcastAction::SkipDisconnected,
                },
            ]
        );
    }

    #[test]
    fn rejects_subscription_without_bot_id() {
        let subscription = BotMarketDataSubscription {
            bot_id: String::new(),
            symbols: vec!["btcusdt".to_string()],
            queue_capacity: 2,
            disconnected: false,
        };

        assert_eq!(
            subscription.validate(),
            Err(MarketDataBroadcastError::MissingBotId)
        );
    }

    #[test]
    fn rejects_subscription_without_symbols() {
        let subscription = BotMarketDataSubscription {
            bot_id: "bot_001".to_string(),
            symbols: Vec::new(),
            queue_capacity: 2,
            disconnected: false,
        };

        assert_eq!(
            subscription.validate(),
            Err(MarketDataBroadcastError::NoSymbolsSubscribed)
        );
    }

    #[test]
    fn rejects_fuller_than_capacity_queue_state() {
        let state = BotQueueState {
            queued_messages: 3,
            capacity: 2,
            disconnected: false,
        };

        assert_eq!(
            state.validate(),
            Err(MarketDataBroadcastError::QueueStateInvalid)
        );
    }

    #[test]
    fn rejects_missing_queue_state_for_matching_bot() {
        let plan = MarketDataBroadcastPlan {
            subscriptions: vec![subscription("bot_001", "btcusdt")],
        };

        assert_eq!(
            plan_market_data_broadcast(&plan, &market_data("btcusdt"), &[]),
            Err(MarketDataBroadcastError::QueueStateMissing)
        );
    }

    #[test]
    fn rejects_invalid_market_data_before_broadcast() {
        let plan = MarketDataBroadcastPlan {
            subscriptions: vec![subscription("bot_001", "btcusdt")],
        };
        let queue_states = [(
            "bot_001".to_string(),
            BotQueueState {
                queued_messages: 0,
                capacity: 2,
                disconnected: false,
            },
        )];
        let mut data = market_data("btcusdt");
        data.price_scaled = 0;

        assert_eq!(
            plan_market_data_broadcast(&plan, &data, &queue_states),
            Err(MarketDataBroadcastError::MarketDataInvalid)
        );
    }
}
