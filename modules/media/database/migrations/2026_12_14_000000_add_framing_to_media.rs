use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("media", |table| {
            // Percentages of the original image. No focal point means the centre; no crop, all of it.
            table.double("focal_x").nullable();
            table.double("focal_y").nullable();
            table.double("crop_x").nullable();
            table.double("crop_y").nullable();
            table.double("crop_width").nullable();
            table.double("crop_height").nullable();
            table.string("crop_aspect").length(10).nullable();
        })
        .await
}
