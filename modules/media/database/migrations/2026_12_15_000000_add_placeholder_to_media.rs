use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("media", |table| {
            // A tiny blurred JPEG as a data: URI, shown until the image loads. `media:placeholders`
            // fills it in for images uploaded before it existed.
            table.text("placeholder").nullable();
        })
        .await
}
