use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::{activity, auth, home, lists, settings, store_filter};

pub fn routes(route: &mut Router) {
    route.get("/", home::show).middleware(Authenticate);

    route.middleware(Authenticate).group(|route| {
        route.get("/lists/new", lists::create_page);
        route.get("/lists/{list}", lists::page);
        route.get("/lists/{list}/edit", lists::edit_page);
        route.get("/activity", activity::page);
        route.get("/settings", settings::show);
        route.put("/store-filter", store_filter::update);
        route.delete("/store-filter", store_filter::destroy);
    });

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::authenticate);
    });

    route.post("/logout", auth::sign_out);

    route.fallback(async || laravel::abort(404));
}
