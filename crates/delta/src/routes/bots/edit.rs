use revolt_database::{util::reference::Reference, Database, PartialBot, User};
use revolt_models::v0::{self, DataEditBot};
use revolt_result::{create_error, Result};
use rocket::State;

use rocket::serde::json::Json;
use validator::Validate;

/// Check a list of requested scopes against the allowed names and drop duplicates
fn clean_scopes(scopes: Vec<String>, allowed: &[&str], field: &str) -> Result<Vec<String>> {
    let mut cleaned: Vec<String> = Vec::new();
    for scope in scopes {
        if !allowed.contains(&scope.as_str()) {
            return Err(create_error!(FailedValidation {
                error: format!("Unknown {field} scope: {scope}"),
            }));
        }
        if !cleaned.contains(&scope) {
            cleaned.push(scope);
        }
    }
    Ok(cleaned)
}

/// # Edit Bot
///
/// Edit bot details by its id.
#[openapi(tag = "Bots")]
#[patch("/<target>", data = "<data>")]
pub async fn edit_bot(
    db: &State<Database>,
    user: User,
    target: Reference<'_>,
    data: Json<DataEditBot>,
) -> Result<Json<v0::BotWithUserResponse>> {
    let data = data.into_inner();
    data.validate().map_err(|error| {
        create_error!(FailedValidation {
            error: error.to_string()
        })
    })?;

    let mut bot = target.as_bot(db).await?;
    if bot.owner != user.id {
        return Err(create_error!(NotFound));
    }

    let mut user = db.fetch_user(&bot.id).await?;
    if let Some(name) = data.name {
        user.update_username(db, name).await?;
    }

    let permissions = data
        .permissions
        .map(|scopes| clean_scopes(scopes, v0::BOT_PERMISSIONS, "permission"))
        .transpose()?;
    let data_access = data
        .data_access
        .map(|scopes| clean_scopes(scopes, v0::BOT_DATA_ACCESS, "data access"))
        .transpose()?;

    if data.public.is_none()
        && data.analytics.is_none()
        && data.interactions_url.is_none()
        && data.terms_of_service_url.is_none()
        && data.privacy_policy_url.is_none()
        && permissions.is_none()
        && data_access.is_none()
        && data.remove.is_empty()
    {
        return Ok(Json(v0::BotWithUserResponse {
            bot: bot.into(),
            user: user.into_self(false).await,
        }));
    }

    let DataEditBot {
        public,
        analytics,
        interactions_url,
        terms_of_service_url,
        privacy_policy_url,
        remove,
        ..
    } = data;

    let partial = PartialBot {
        public,
        analytics,
        interactions_url,
        terms_of_service_url,
        privacy_policy_url,
        permissions,
        data_access,
        ..Default::default()
    };

    bot.update(
        db,
        partial,
        remove
            .into_iter()
            .map(|v| v.into())
            .collect(),
    )
    .await?;

    Ok(Json(v0::BotWithUserResponse {
        bot: bot.into(),
        user: user.into_self(false).await,
    }))
}

#[cfg(test)]
mod test {
    use crate::{rocket, util::test::TestHarness};
    use revolt_database::Bot;
    use revolt_models::v0::{self, FieldsBot};
    use rocket::http::{ContentType, Header, Status};

    #[rocket::async_test]
    async fn edit_bot() {
        let harness = TestHarness::new().await;
        let (_, session, user) = harness.new_user().await;

        let (bot, _) = Bot::create(&harness.db, TestHarness::rand_string(), &user, None)
            .await
            .expect("`Bot`");

        let response = harness
            .client
            .patch(format!("/bots/{}", bot.id))
            .header(ContentType::JSON)
            .body(
                json!(v0::DataEditBot {
                    public: Some(true),
                    permissions: Some(vec![
                        "ViewChannel".to_string(),
                        "SendMessage".to_string(),
                    ]),
                    data_access: Some(vec!["MessageText".to_string()]),
                    privacy_policy_url: Some("https://example.com/privacy".to_string()),
                    remove: vec![FieldsBot::Token],
                    ..Default::default()
                })
                .to_string(),
            )
            .header(Header::new("x-session-token", session.token.to_string()))
            .dispatch()
            .await;

        assert_eq!(response.status(), Status::Ok);

        let updated_bot: v0::Bot = response.into_json().await.expect("`Bot`");
        assert!(!bot.public);
        assert!(updated_bot.public);
        assert_eq!(updated_bot.permissions, vec!["ViewChannel", "SendMessage"]);
        assert_eq!(updated_bot.data_access, vec!["MessageText"]);
        assert_eq!(updated_bot.privacy_policy_url, "https://example.com/privacy");
    }
}
