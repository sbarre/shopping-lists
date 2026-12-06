use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("group_item", |table| {
            table.foreign_id("item_id").references("items").cascade_on_delete();
            table.foreign_id("group_id").references("groups").cascade_on_delete();
            table.primary(["item_id", "group_id"]);
        })
        .await
}