Polymarket Documentation
Build on the world’s largest prediction market. APIs, SDKs, and tools for prediction market developers.
Developer Quickstart
Make your first API request in minutes. Learn the basics of the Polymarket platform, fetch market data, place orders, and redeem winning positions.

Get Started →


Rust
use polymarket_client_sdk_v2::clob::{Client, Config};
use polymarket_client_sdk_v2::clob::types::Side;
use polymarket_client_sdk_v2::types::dec;

let client = Client::new(host, Config::default())?.authentication_builder(&signer).authenticate().await?;
let order = client.limit_order().token_id(token_id).price(dec!(0.50)).size(dec!(10)).side(Side::Buy).build().await?;
let signed = client.sign(&signer, order).await?;
let response = client.post_order(signed).await?;
Get Familiar with Polymarket
Learn the fundamentals, explore our APIs, and start building on the world’s largest prediction market.