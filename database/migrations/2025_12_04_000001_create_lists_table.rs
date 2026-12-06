use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("lists", |table| {
            table.id();
            table.foreign_id("created_by").references("users");
            table.string("name");
            table.boolean("shared").default(true);
            table.timestamps();
        })
        .await
}