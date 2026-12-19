use revolt_database::util::permissions::DatabasePermissionQuery;
use revolt_database::{util::reference::Reference, Channel, Database, User};
use revolt_models::v0;
use revolt_permissions::{calculate_server_permissions, ChannelPermission};
use revolt_result::{create_error, Result};

use rocket::serde::json::Json;
use rocket::State;
use validator::Validate;

/// # Create Channel
///
/// Create a new Text or Voice channel.
#[openapi(tag = "Server Information")]
#[post("/<server>/channels", data = "<data>")]
pub async fn create_server_channel(
    db: &State<Database>,
    user: User,
    server: Reference<'_>,
    data: Json<v0::DataCreateServerChannel>,
) -> Result<Json<v0::Channel>> {
    let data = data.into_inner();
    data.validate().map_err(|error| {
        create_error!(FailedValidation {
            error: error.to_string()
        })
    })?;

    let mut server = server.as_server(db).await?;
    let mut query = DatabasePermissionQuery::new(db, &user).server(&server);
    calculate_server_permissions(&mut query)
        .await
        .throw_if_lacking_channel_permission(ChannelPermission::ManageChannel)?;

    let channel = Channel::create_server_channel(db, &mut server, data, true).await?;
    db.record_action(&server.id, &user.id, "Created channel", channel.id())
        .await;
    Ok(Json(channel.into()))
}

// A distinct endpoint ensures an older server cannot ignore a privacy flag.
#[openapi(tag = "Server Information")]
#[post("/<server>/channels/private?<roles>", data = "<data>")]
pub async fn create_private_channel(
    db: &State<Database>,
    user: User,
    server: Reference<'_>,
    roles: Option<String>,
    data: Json<v0::DataCreateServerChannel>,
) -> Result<Json<v0::Channel>> {
    let data = data.into_inner();
    data.validate().map_err(|error| {
        create_error!(FailedValidation {
            error: error.to_string()
        })
    })?;
    let mut server = server.as_server(db).await?;
    let mut query = DatabasePermissionQuery::new(db, &user).server(&server);
    let permissions = calculate_server_permissions(&mut query).await;
    permissions.throw_if_lacking_channel_permission(ChannelPermission::ManageChannel)?;
    permissions.throw_if_lacking_channel_permission(ChannelPermission::ManagePermissions)?;
    let roles: Vec<String> = roles
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    if roles.iter().any(|id| !server.roles.contains_key(id)) {
        return Err(create_error!(InvalidOperation));
    }
    let channel =
        Channel::create_channel_with_access(db, &mut server, data, true, Some(roles)).await?;
    db.record_action(
        &server.id,
        &user.id,
        "Created private channel",
        channel.id(),
    )
    .await;
    Ok(Json(channel.into()))
}

#[openapi(tag = "Server Information")]
#[get("/<server>/audit")]
pub async fn audit(
    db: &State<Database>,
    user: User,
    server: Reference<'_>,
) -> Result<Json<Vec<(i64, String, String, String)>>> {
    let server = server.as_server(db).await?;
    let mut query = DatabasePermissionQuery::new(db, &user).server(&server);
    calculate_server_permissions(&mut query)
        .await
        .throw_if_lacking_channel_permission(ChannelPermission::ManageServer)?;
    db.recent_actions(&server.id).await.map(Json)
}
