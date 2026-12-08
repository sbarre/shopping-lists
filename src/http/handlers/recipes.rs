use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::{Created, NoContent};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::activity::Named;
use crate::http::handlers::items;
use crate::models::{Item, List, Recipe, User, status};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct RecipeInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    /// Where the recipe came from, for reference: an `http` or `https` URL.
    #[validate(url, max_length(2048))]
    pub source_url: Option<String>,
    #[validate(required, exists(List::id))]
    pub list: i64,
    #[serde(default)]
    #[validate(each(required, max_length(255)))]
    pub items: Vec<String>,
}

/// A recipe as Home lists it.
#[derive(Serialize)]
pub struct RecipeSummary {
    pub id: i64,
    pub name: String,
    pub list: Option<Named>,
    pub items_count: u64,
}

/// A recipe as the list page filters by it.
#[derive(Serialize)]
pub struct RecipeFilter {
    pub id: i64,
    pub name: String,
    pub item_ids: Vec<i64>,
}

/// A recipe with its list and items, alphabetically.
#[derive(Serialize)]
pub struct RecipeDetails {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub source_url: Option<String>,
    pub list: Option<Named>,
    pub items: Vec<Item>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<RecipeSummary>>> {
    Ok(Json(visible(&user).await?))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<RecipeInput>,
) -> laravel::Result<Created<RecipeDetails>> {
    let list = chosen_list(&input, &user).await?;
    ensure_unique(&input.name, None).await?;

    let recipe = create!(Recipe {
        name: input.name.as_str(),
        description: input.description.clone(),
        source_url: input.source_url.clone(),
        list_id: Some(list.id),
    })
    .await?;
    save_items(&recipe, &list, &user, &input.items).await?;

    Ok(Created(details(&recipe).await?))
}

pub async fn show(Authenticated(user): Authenticated<User>, recipe: Recipe) -> laravel::Result<Json<RecipeDetails>> {
    ensure_visible(&recipe, &user).await?;

    Ok(Json(details(&recipe).await?))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut recipe: Recipe,
    Valid(input): Valid<RecipeInput>,
) -> laravel::Result<Json<RecipeDetails>> {
    ensure_visible(&recipe, &user).await?;

    let list = chosen_list(&input, &user).await?;
    ensure_unique(&input.name, Some(recipe.id)).await?;

    update!(recipe {
        name: input.name.as_str(),
        description: input.description.clone(),
        source_url: input.source_url.clone(),
        list_id: Some(list.id),
    })
    .await?;
    save_items(&recipe, &list, &user, &input.items).await?;

    Ok(Json(details(&recipe).await?))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut recipe: Recipe) -> laravel::Result<NoContent> {
    ensure_visible(&recipe, &user).await?;

    update!(recipe {
        status: status::DELETED
    })
    .await?;

    Ok(NoContent)
}

pub async fn create_page(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let recipe: Option<RecipeDetails> = None;
    let lists = list_choices(&user).await?;

    Ok(inertia::render("Recipes/Edit", props! { recipe, lists }))
}

pub async fn page(Authenticated(user): Authenticated<User>, recipe: Recipe) -> laravel::Result<Page> {
    ensure_visible(&recipe, &user).await?;

    let recipe = Some(details(&recipe).await?);
    let lists = list_choices(&user).await?;

    Ok(inertia::render("Recipes/Edit", props! { recipe, lists }))
}

/// The recipes the user can see, alphabetically ignoring case.
pub async fn visible(user: &User) -> laravel::Result<Vec<RecipeSummary>> {
    let lists = List::visible(user).await?;
    let active: Vec<i64> = List::query().filter(List::active()).pluck(List::id).await?;
    let mut summaries = Vec::new();

    for recipe in Recipe::query()
        .filter(Recipe::active())
        .with_count(Recipe::items)
        .order_by(db::raw!("lower(name)"))
        .get()
        .await?
    {
        let list = match recipe.list_id {
            // A deleted list counts as none.
            Some(id) if !active.contains(&id) => None,
            None => None,
            Some(id) => match lists.iter().find(|list| list.id == id) {
                Some(list) => Some(named(list)),
                None => continue,
            },
        };

        summaries.push(RecipeSummary {
            id: recipe.id,
            name: recipe.name.clone(),
            list,
            items_count: recipe.items.count(),
        });
    }

    Ok(summaries)
}

/// The list's own recipes, alphabetically ignoring case, to filter it by.
pub async fn on_list(list: &List) -> laravel::Result<Vec<RecipeFilter>> {
    let recipes = Recipe::query()
        .filter(Recipe::list_id.eq(list.id) & Recipe::active())
        .with(Recipe::items)
        .order_by(db::raw!("lower(name)"))
        .get()
        .await?;

    Ok(recipes
        .into_iter()
        .map(|recipe| RecipeFilter {
            id: recipe.id,
            item_ids: recipe.items.iter().map(|item| item.id).collect(),
            name: recipe.name,
        })
        .collect())
}

/// The recipe's list, for acting on its items; a recipe without one can't.
pub async fn list_of(recipe: &Recipe, user: &User) -> laravel::Result<List> {
    ensure_visible(recipe, user).await?;

    match recipe.active_list().await? {
        Some(list) => Ok(list),
        None => invalid!(list => "This recipe has no list. Choose one and save it first."),
    }
}

async fn ensure_visible(recipe: &Recipe, user: &User) -> laravel::Result<()> {
    if !recipe.is_visible_to(user).await? {
        laravel::abort!(404);
    }

    Ok(())
}

async fn chosen_list(input: &RecipeInput, user: &User) -> laravel::Result<List> {
    let list = List::find_or_fail(input.list).await?;

    if !list.is_visible_to(user).await? {
        invalid!(list => "Choose a list you can see.");
    }

    Ok(list)
}

async fn ensure_unique(name: &str, except: Option<i64>) -> laravel::Result<()> {
    let same = Recipe::query()
        .filter(db::raw!("lower(name) = lower({name})"))
        .filter(Recipe::active())
        .first()
        .await?;

    if same.is_some_and(|other| Some(other.id) != except) {
        invalid!(name => "Another recipe already has this name.");
    }

    Ok(())
}

/// Finds or creates each named item (new ones bought), makes them the recipe's,
/// and puts any not yet on its list there as they are.
async fn save_items(recipe: &Recipe, list: &List, user: &User, names: &[String]) -> laravel::Result<()> {
    let mut ids = Vec::new();

    for name in names {
        let item = match items::named(name).await? {
            Some(item) => item,
            None => {
                create!(Item {
                    name: name.as_str(),
                    purchased: true
                })
                .await?
            }
        };

        if ids.contains(&item.id) {
            continue;
        }

        ids.push(item.id);

        if list.items().joined().find(item.id).await?.is_none() {
            items::put_on(list, user, &item).await?;
        }
    }

    recipe.items().sync(&ids).await?;

    Ok(())
}

async fn details(recipe: &Recipe) -> laravel::Result<RecipeDetails> {
    let list = recipe.active_list().await?.map(|list| named(&list));

    let mut items = recipe.items().query().with((Item::groups, Item::stores)).get().await?;
    items.sort_by_key(|item| item.name.to_lowercase());

    Ok(RecipeDetails {
        id: recipe.id,
        name: recipe.name.clone(),
        description: recipe.description.clone(),
        source_url: recipe.source_url.clone(),
        list,
        items,
    })
}

async fn list_choices(user: &User) -> laravel::Result<Vec<Named>> {
    Ok(List::visible(user).await?.iter().map(named).collect())
}

fn named(list: &List) -> Named {
    Named {
        id: list.id,
        name: list.name.clone(),
    }
}
