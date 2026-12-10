use revolt_database::{
    util::{permissions::DatabasePermissionQuery, reference::Reference},
    Database, RelationshipStatus, User,
};
use revolt_models::v0;
use revolt_permissions::{calculate_user_permissions, UserPermission};
use revolt_result::Result;
use rocket::{serde::json::Json, State};

/// # Fetch User Profile
///
/// Retrieve a user's profile data.
///
/// Will fail if you do not have permission to access the other user's profile.
#[openapi(tag = "User Information")]
#[get("/<target>/profile")]
pub async fn profile(
    db: &State<Database>,
    user: User,
    target: Reference<'_>,
) -> Result<Json<v0::UserProfile>> {
    if user.id == target.id {
        return Ok(Json(user.profile.map(Into::into).unwrap_or_default()));
    }

    let target = target.as_user(db).await?;

    let mut query = DatabasePermissionQuery::new(db, &user).user(&target);
    calculate_user_permissions(&mut query)
        .await
        .throw_if_lacking_user_permission(UserPermission::ViewProfile)?;

    // Gangio: private profiles (users.flags bits set from the web client's privacy settings).
    // Bio and banner stay hidden from people who aren't allowed to see them.
    const PROFILE_FRIENDS_ONLY: i32 = 1 << 16;
    const PROFILE_ONLY_ME: i32 = 1 << 17;
    let flags = target.flags.unwrap_or_default();
    let hidden = !user.privileged
        && (flags & PROFILE_ONLY_ME != 0
            || (flags & PROFILE_FRIENDS_ONLY != 0
                && user.relationship_with(&target.id) != RelationshipStatus::Friend));
    if hidden {
        return Ok(Json(Default::default()));
    }

    Ok(Json(target.profile.map(Into::into).unwrap_or_default()))
}
