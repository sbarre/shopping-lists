use laravel::db::{self, AnyTransaction};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("item_list", |table| {
            table.foreign_id("list_id").references("lists").cascade_on_delete();
            table.foreign_id("item_id").references("items").cascade_on_delete();
            table.decimal("quantity", 8, 3).default(1);
            table.boolean("purchased").default(false);
            table.timestamps();
            table.primary(["list_id", "item_id"]);
        })
        .await?;

    // shortcut: copies items one-to-one, so same-named items stay separate; fine for a fresh database...
    db::query!(
        "INSERT INTO item_list (list_id, item_id, quantity, purchased, created_at, updated_at)
         SELECT list_id, id, quantity, purchased, created_at, updated_at FROM items"
    )
    .update()
    .await?;

    tx.schema()
        .alter("items", |table| {
            table.drop_foreign(["list_id"]);
            table.drop_column(["list_id", "quantity", "purchased"]);
        })
        .await?;

    // One catalogue item per name, ignoring case...
    tx.query("CREATE UNIQUE INDEX items_name_lower_unique ON items (lower(name))")
        .statement()
        .await?;

    Ok(())
}
