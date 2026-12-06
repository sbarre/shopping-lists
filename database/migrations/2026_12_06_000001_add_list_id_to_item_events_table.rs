use laravel::db::{self, AnyTransaction};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("item_events", |table| {
            // Unconstrained like item_id: activity must outlive the list's items...
            table.integer("list_id").nullable();
        })
        .await?;

    // Events of items deleted before now have nothing to backfill from and stay null...
    db::query!(
        "UPDATE item_events SET list_id = (SELECT items.list_id FROM items WHERE items.id = item_events.item_id)"
    )
    .update()
    .await?;

    Ok(())
}
