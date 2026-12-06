use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("recipes", |table| {
            table.id();
            table.string("name");
            table.text("description").nullable();
            // Deleting its list leaves the recipe, with no list...
            table.foreign_id("list_id").nullable().references("lists").null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.query("CREATE UNIQUE INDEX recipes_name_lower_unique ON recipes (lower(name))")
        .statement()
        .await?;

    tx.schema()
        .create("item_recipe", |table| {
            table.foreign_id("item_id").references("items").cascade_on_delete();
            table.foreign_id("recipe_id").references("recipes").cascade_on_delete();
            table.primary(["item_id", "recipe_id"]);
        })
        .await
}
