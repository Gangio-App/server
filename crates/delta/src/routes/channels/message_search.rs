use revolt_database::{
    util::{permissions::DatabasePermissionQuery, reference::Reference},
    Database, Message, MessageFilter, MessageQuery, MessageTimePeriod, User,
};
use revolt_models::v0;
use revolt_permissions::{calculate_channel_permissions, ChannelPermission, PermissionQuery};
use revolt_result::{create_error, Result};
use rocket::{serde::json::Json, State};
use validator::Validate;

/// # Search for Messages
///
/// This route searches for messages within the given parameters.
#[openapi(tag = "Messaging")]
#[post("/<target>/search", data = "<options>")]
pub async fn search(
    db: &State<Database>,
    user: User,
    target: Reference<'_>,
    options: Json<v0::DataMessageSearch>,
) -> Result<Json<v0::BulkMessageResponse>> {
    if user.bot.is_some() {
        return Err(create_error!(IsBot));
    }

    let options = options.into_inner();
    options.validate().map_err(|error| {
        create_error!(FailedValidation {
            error: error.to_string()
        })
    })?;

    let channel = target.as_channel(db).await?;
    let mut access = DatabasePermissionQuery::new(db, &user).channel(&channel);
    let permissions = calculate_channel_permissions(&mut access).await;
    permissions.throw_if_lacking_channel_permission(ChannelPermission::ViewChannel)?;
    permissions.throw_if_lacking_channel_permission(ChannelPermission::ReadMessageHistory)?;
    for ids in [&options.authors, &options.mentions]
        .iter()
        .filter_map(|v| v.as_ref())
    {
        if ids.len() > 100 || ids.iter().any(|id| id.len() != 26) {
            return Err(create_error!(InvalidOperation));
        }
    }
    if options.filename.as_ref().map_or(false, |s| s.len() > 128)
        || !matches!(
            options.has.as_deref(),
            None | Some("file" | "image" | "video" | "sound" | "embed" | "link")
        )
    {
        return Err(create_error!(InvalidOperation));
    }
    let channels = if options.server_scope == Some(true) {
        let id = channel
            .server()
            .ok_or_else(|| create_error!(InvalidOperation))?;
        let server = db.fetch_server(id).await?;
        let mut base = DatabasePermissionQuery::new(db, &user).server(&server);
        if !base.are_we_a_member().await {
            return Err(create_error!(NotFound));
        }
        let mut ids = Vec::new();
        for candidate in db.fetch_channels(&server.channels).await? {
            if candidate.server() != Some(id) {
                continue;
            }
            let mut query = base.clone().channel(&candidate);
            let p = calculate_channel_permissions(&mut query).await;
            if p.has_channel_permission(ChannelPermission::ViewChannel)
                && p.has_channel_permission(ChannelPermission::ReadMessageHistory)
            {
                ids.push(candidate.id().to_owned());
            }
        }
        Some(ids)
    } else {
        None
    };

    let v0::DataMessageSearch {
        server_scope: _,
        authors,
        mentions,
        has,
        filename,
        query,
        pinned,
        limit,
        before,
        after,
        sort,
        include_users,
    } = options;

    Message::fetch_with_users(
        db,
        MessageQuery {
            filter: MessageFilter {
                channel: if channels.is_none() {
                    Some(channel.id().to_string())
                } else {
                    None
                },
                channels,
                authors,
                mentions,
                has,
                filename,
                query,
                pinned,
                ..Default::default()
            },
            time_period: MessageTimePeriod::Absolute {
                before,
                after,
                sort: Some(sort),
            },
            limit,
        },
        &user,
        include_users,
        channel.server(),
    )
    .await
    .map(Json)
}
