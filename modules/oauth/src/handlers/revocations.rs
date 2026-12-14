//! RFC 7009: forgets a token. A refresh token takes its whole connection with it. Unknown tokens
//! get the same answer, so nothing is learned by trying.

use laravel::prelude::*;

use crate::flow::fields;
use crate::models::OauthConnection;
use crate::tokens::{self, Kind};

pub async fn store(request: Request) -> laravel::Result<Response> {
    let fields = fields(&request);
    let token = fields.get("token").map(String::as_str).unwrap_or_default();

    if let Some(record) = tokens::find(token, &[Kind::Access, Kind::Refresh]).await? {
        if record.kind == Kind::Refresh.as_str() {
            if let Some(connection) = OauthConnection::find(record.oauth_connection_id).await? {
                connection.delete().await?;
            }
        } else {
            record.delete().await?;
        }
    }
    Ok(().with_status(200))
}
