//! The comment moderation queue under `/api/v1/comments`, while the comments module is on. These
//! run that module's own tools (`comments_list`, `comments_moderate`), so moderating here is the
//! same as in Admin → Comments: the same queue, counts and audit entries. The api module can't
//! depend on the comments module, which a site may leave out, so it finds them by name.

use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_kernel::tools;

use crate::content::object;
use crate::guard::require_scope;
use crate::scopes;

const SCOPE: &str = "comments:moderate";

#[laravel::query]
pub struct Filters {
    /// `pending` (the queue, by default), `approved` or `spam`.
    status: Option<String>,
    limit: Option<u64>,
    offset: Option<u64>,
}

/// Comments with a status, newest first, with the page each is on and how many have each status.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<Filters>,
) -> laravel::Result<Json<Value>> {
    moderates(&user).await?;
    let input = json!({ "status": filters.status, "limit": filters.limit, "offset": filters.offset });
    Ok(Json(run(&user, "comments_list", input).await?))
}

/// Sets a comment's `status`: `approved` shows it, `spam` hides it as spam, `pending` holds it.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    moderates(&user).await?;
    let body = object(request.json::<Value>()?)?;
    let Some(status) = body.get("status").and_then(Value::as_str) else {
        invalid!(status => "The status must be approved, spam or pending.");
    };
    let input = json!({ "id": id, "status": status });
    Ok(Json(run(&user, "comments_moderate", input).await?))
}

/// `404` while the comments module is off, so there's nothing to moderate; otherwise the token
/// needs `comments:moderate`.
async fn moderates(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(scopes::find(SCOPE).is_some(), 404)?;
    require_scope(user, SCOPE).await
}

/// Runs the switched-on comments module's tool `name` for `user`, or `404` while it's off.
async fn run(user: &User, name: &str, input: Value) -> laravel::Result<Value> {
    let config = laravel::config();
    let tool = tools::all(&config)
        .into_iter()
        .find(|tool| tool.name == name)
        .ok_or_else(|| laravel::abort(404))?;
    if let Some(permission) = tool.permission {
        laravel::abort_unless(user.can_do(permission).await?, 403)?;
    }
    (tool.run)(user, input).await
}
