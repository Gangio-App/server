use crate::Database;
use revolt_result::Result;

impl Database {
    /// A bounded activity stream. Never store message content or account credentials.
    pub async fn record_action(&self, server: &str, actor: &str, action: &str, target: &str) {
        #[cfg(feature = "mongodb")]
        if let Database::MongoDb(db) = self {
            let item = doc! { "actor":actor, "action":action, "target":target,
            "time": bson::DateTime::now().timestamp_millis() };
            if let Err(e) = db
                .col::<bson::Document>("server_audit")
                .update_one(
                    doc! {"_id":server},
                    doc! {"$push":{"entries":{"$each":[item],"$slice":-200}}},
                )
                .with_options(
                    mongodb::options::UpdateOptions::builder()
                        .upsert(true)
                        .build(),
                )
                .await
            {
                warn!("Failed to record server action: {}", e);
            }
        }
    }

    pub async fn recent_actions(&self, server: &str) -> Result<Vec<(i64, String, String, String)>> {
        #[cfg(feature = "mongodb")]
        if let Database::MongoDb(db) = self {
            let data = db
                .col::<bson::Document>("server_audit")
                .find_one(doc! {"_id": server})
                .await
                .map_err(|_| create_database_error!("find_one", "server_audit"))?;
            if let Some(data) = data {
                return Ok(data
                    .get_array("entries")
                    .into_iter()
                    .flatten()
                    .rev()
                    .filter_map(|v| {
                        let d = v.as_document()?;
                        Some((
                            d.get_i64("time").ok()?,
                            d.get_str("actor").ok()?.to_owned(),
                            d.get_str("action").ok()?.to_owned(),
                            d.get_str("target").ok()?.to_owned(),
                        ))
                    })
                    .collect());
            }
        }
        Ok(Vec::new())
    }
}
