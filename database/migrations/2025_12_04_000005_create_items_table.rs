use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("items", |table| {
            table.id();
            table.foreign_id("list_id").references("lists").cascade_on_delete();
            table.string("name");
            table.decimal("quantity", 8, 3).default(1);
            table.boolean("purchased").default(false);
            table.timestamps();
        })
        .await
}