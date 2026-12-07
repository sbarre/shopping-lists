use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, model};
use laravel::time::Timestamp;

use crate::models::{Item, List, User, status};

/// A named set of catalogue items bought together, kept on a list (intent/recipes.md).
#[model]
pub struct Recipe {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub list_id: Option<i64>,
    #[serde(skip)]
    #[default]
    pub status: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub list: BelongsTo<Option<List>>,
    #[belongs_to_many]
    pub items: BelongsToMany<Item>,
}

impl Recipe {
    /// Not deleted.
    pub fn active() -> Condition {
        Recipe::status.eq(status::ACTIVE)
    }

    /// A recipe follows its list's visibility; with no list, everyone sees it.
    pub async fn is_visible_to(&self, user: &User) -> laravel::Result<bool> {
        let Some(list_id) = self.list_id else {
            return Ok(true);
        };

        match List::find(list_id).await? {
            Some(list) => list.is_visible_to(user).await,
            None => Ok(true),
        }
    }
}
