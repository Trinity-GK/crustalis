//! RFC 9728 at the path-suffixed address (`/.well-known/oauth-protected-resource/api/mcp`), which
//! clients ask first for the resource at `/api/mcp`. The same document as `resource_metadata`.

use laravel::prelude::*;
use serde_json::Value;

use super::resource_metadata;

pub async fn show(request: Request) -> laravel::Result<Json<Value>> {
    resource_metadata::show(request).await
}
