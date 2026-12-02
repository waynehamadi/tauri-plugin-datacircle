//! The commands the webview invokes, as `plugin:datacircle|<command>`: each answers with the API's JSON as it came.

use serde_json::value::RawValue;
use tauri::{State, command};

use crate::{
    Datacircle, Error, ProviderPlans, Search,
    client::{best_query, provider_query},
};

#[command]
pub(crate) async fn list_apis(datacircle: State<'_, Datacircle>) -> Result<Box<RawValue>, Error> {
    datacircle.json(&["apis"], &[]).await
}

#[command]
pub(crate) async fn best_plans(
    datacircle: State<'_, Datacircle>,
    slug: String,
    limit: Option<u32>,
) -> Result<Box<RawValue>, Error> {
    datacircle.json(&["apis", &slug, "best"], &best_query(limit)).await
}

#[command]
pub(crate) async fn search_plans(
    datacircle: State<'_, Datacircle>,
    search: Option<Search>,
) -> Result<Box<RawValue>, Error> {
    let query = search.unwrap_or_default().query_pairs();
    datacircle.json(&["plans"], &query).await
}

#[command]
pub(crate) async fn provider(
    datacircle: State<'_, Datacircle>,
    slug: String,
    plans: Option<ProviderPlans>,
) -> Result<Box<RawValue>, Error> {
    datacircle
        .json(&["providers", &slug], &provider_query(plans.unwrap_or_default()))
        .await
}
