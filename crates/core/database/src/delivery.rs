use crate::Database;
use revolt_models::v0::Channel;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Delivery {
    pub blocked: HashSet<String>,
    pub mobile_off: HashSet<String>,
}

pub async fn delivery(
    db: &Database,
    channel: &Channel,
    users: &[String],
    kind: &str,
) -> revolt_result::Result<Delivery> {
    let mut result = Delivery::default();
    let Channel::TextChannel { server, id, .. } = channel else {
        return Ok(result);
    };
    if users.is_empty() {
        return Ok(result);
    }
    let settings: HashMap<String, Value> = match db {
        #[cfg(feature = "mongodb")]
        Database::MongoDb(mongo) => mongo.notification_preferences(users).await?,
        _ => return Ok(result),
    };
    let community = db.fetch_server(server).await?;
    let category = community
        .categories
        .iter()
        .flatten()
        .find(|c| c.channels.contains(id))
        .map(|c| format!("category-{}-{}", server, c.id));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let muted = |v: &Value| {
        v.is_object()
            && v["until"]
                .as_i64()
                .map_or(true, |until| until == 0 || until > now)
    };
    for (uid, p) in settings {
        let alerts = &p["alerts"][server];
        let level = p["channel"][id]
            .as_str()
            .or_else(|| category.as_ref().and_then(|key| p["channel"][key].as_str()))
            .or_else(|| p["server"][server].as_str());
        if level == Some("none")
            || muted(&p["server_mutes"][server])
            || muted(&p["channel_mutes"][id])
            || (!kind.is_empty() && level != Some("all") && alerts[kind] == true)
        {
            result.blocked.insert(uid);
        } else if alerts["mobileOff"] == true {
            result.mobile_off.insert(uid);
        }
    }
    Ok(result)
}
