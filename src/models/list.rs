use laravel::model::{BelongsToMany, HasMany, model};
use laravel::time::Timestamp;

use crate::models::{Item, Person, User};

#[model]
pub struct List {
    pub id: i64,
    pub created_by: i64,
    pub name: String,
    #[default]
    pub shared: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(table = "list_user", foreign_join_key = "list_id", related_join_key = "user_id")]
    pub visible_to: BelongsToMany<Person>,
    #[has_many]
    pub items: HasMany<Item>,
}

impl List {
    /// Restricted lists are visible to their creator and named members only.
    pub async fn is_visible_to(&self, user: &User) -> laravel::Result<bool> {
        if self.shared || self.created_by == user.id {
            return Ok(true);
        }

        let member_ids: Vec<i64> = self.visible_to().query().pluck(Person::id).await?;

        Ok(member_ids.contains(&user.id))
    }
}
