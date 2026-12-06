use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{activity, auth, groups, items, lists, stores, users};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.post("/login", auth::login);
    route.post("/logout", auth::logout);
    route.get("/me", auth::me);
    route.get("/users", users::index);

    route.get("/lists", lists::index);
    route.post("/lists", lists::store);
    route.get("/lists/{list}", lists::show);
    route.patch("/lists/{list}", lists::update);
    route.delete("/lists/{list}", lists::destroy);

    route.get("/lists/{list}/items", items::index);
    route.post("/lists/{list}/items", items::store);
    route.get("/items", items::search);
    route.patch("/items/{item}", items::update);
    route.delete("/items/{item}", items::destroy);
    route.get("/items/{item}/events", items::events);
    route.get("/events", activity::index);

    route.get("/groups", groups::index);
    route.post("/groups", groups::store);
    route.patch("/groups/{group}", groups::update);
    route.delete("/groups/{group}", groups::destroy);

    route.get("/stores", stores::index);
    route.post("/stores", stores::store);
    route.patch("/stores/{store}", stores::update);
    route.delete("/stores/{store}", stores::destroy);
}
