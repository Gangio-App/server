//! Process-wide event hub: one Redis subscriber for every connection on this gateway.

use backplane::fanout::{Hub, HubConfig};
use once_cell::sync::OnceCell;
use redis_kiss::{PayloadType, REDIS_PAYLOAD_TYPE, REDIS_URI};
use revolt_config::report_internal_error;
use revolt_database::events::client::EventV1;

static HUB: OnceCell<Hub<EventV1>> = OnceCell::new();

fn env_usize(key: &str, default: usize) -> usize {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Connect the hub. Call once at startup.
pub async fn connect() {
    let config = HubConfig {
        connection_queue: env_usize("BACKPLANE_CONNECTION_QUEUE", 2048),
        redis_buffer: env_usize("BACKPLANE_REDIS_BUFFER", 65_536),
    };

    let hub = Hub::connect(&REDIS_URI, config, |message| match *REDIS_PAYLOAD_TYPE {
        PayloadType::Json => message
            .value
            .as_str()
            .and_then(|s| report_internal_error!(serde_json::from_str::<EventV1>(s.as_ref())).ok()),
        PayloadType::Msgpack => message
            .value
            .as_bytes()
            .and_then(|b| report_internal_error!(rmp_serde::from_slice::<EventV1>(b)).ok()),
        PayloadType::Bincode => message
            .value
            .as_bytes()
            .and_then(|b| report_internal_error!(bincode::deserialize::<EventV1>(b)).ok()),
    })
    .await
    .expect("Failed to connect the event hub to Redis");

    HUB.set(hub).ok();
    info!("Event hub connected (one Redis subscriber for this gateway)");
}

/// The hub for this process.
pub fn get() -> &'static Hub<EventV1> {
    HUB.get().expect("event hub not connected")
}
