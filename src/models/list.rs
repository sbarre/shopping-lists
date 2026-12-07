use laravel::db::Condition;
use laravel::model::{BelongsToMany, model};
use laravel::time::Timestamp;

use crate::models::{Group, Item, ListEntry, Person, Store, User, status};

#[model]
pub struct List {
    pub id: i64,
    pub created_by: i64,
    pub name: String,
    #[default]
    pub shared: bool,
    #[serde(skip)]
    #[default]
    pub status: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many(table = "list_user", foreign_join_key = "list_id", related_join_key = "user_id")]
    pub visible_to: BelongsToMany<Person>,
    #[belongs_to_many]
    pub items: BelongsToMany<Item, ListEntry>,
    #[belongs_to_many]
    pub groups: BelongsToMany<Group>,
    #[belongs_to_many]
    pub stores: BelongsToMany<Store>,
}

impl List {
    /// Not deleted.
    pub fn active() -> Condition {
        List::status.eq(status::ACTIVE)
    }

    /// Every list the user can see, newest first.
    pub async fn visible(user: &User) -> laravel::Result<Vec<List>> {
        let mut visible = Vec::new();

        for list in List::query()
            .filter(List::active())
            .order_by(List::id.desc())
            .get()
            .await?
        {
            if list.is_visible_to(user).await? {
                visible.push(list);
            }
        }

        Ok(visible)
    }

    /// Restricted lists are visible to their creator and named members only.
    pub async fn is_visible_to(&self, user: &User) -> laravel::Result<bool> {
        if self.status != status::ACTIVE {
            return Ok(false);
        }

        if self.shared || self.created_by == user.id {
            return Ok(true);
        }

        let member_ids: Vec<i64> = self.visible_to().query().pluck(Person::id).await?;

        Ok(member_ids.contains(&user.id))
    }
}
