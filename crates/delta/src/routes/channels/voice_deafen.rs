use revolt_database::{
    events::client::EventV1,
    util::reference::Reference,
    voice::{get_voice_state, update_voice_state},
    Database, User,
};
use revolt_models::v0::PartialUserVoiceState;
use revolt_result::{create_error, Result};
use rocket::{serde::json::Json, State};
use rocket_empty::EmptyResponse;
use serde::Deserialize;

#[derive(Deserialize, JsonSchema)]
pub struct DataDeafen {
    deafened: bool,
}

/// # Set Deafened
/// Tell everyone in the call that you deafened (or undeafened) yourself.
/// Deafening is done on your own device; this only updates what others see.
#[openapi(tag = "Voice")]
#[put("/<target>/voice/deafen", data = "<data>")]
pub async fn deafen(
    db: &State<Database>,
    user: User,
    target: Reference<'_>,
    data: Json<DataDeafen>,
) -> Result<EmptyResponse> {
    let channel = target.as_channel(db).await?;

    if get_voice_state(channel.id(), channel.server(), &user.id)
        .await?
        .is_none()
    {
        return Err(create_error!(NotConnected));
    }

    let partial = PartialUserVoiceState {
        is_receiving: Some(!data.deafened),
        ..Default::default()
    };
    update_voice_state(channel.id(), channel.server(), &user.id, &partial).await?;

    EventV1::UserVoiceStateUpdate {
        id: user.id.clone(),
        channel_id: channel.id().to_string(),
        data: partial,
    }
    .p(channel.id().to_string())
    .await;

    Ok(EmptyResponse)
}
