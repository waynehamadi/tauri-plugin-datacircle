//! Datacircle's open API in Tauri 2 apps: find the best GTM APIs. Four commands the webview invokes through the
//! plugin's bindings, `@datacircle/tauri-plugin` on npm, and a client in the app's state for its Rust side. No key.
//! More at <https://datacircle.dev>
//!
//! ```no_run
//! use tauri_plugin_datacircle::DatacircleExt;
//!
//! fn plugins<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
//!     builder.plugin(tauri_plugin_datacircle::init())
//! }
//!
//! async fn best<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<(), tauri_plugin_datacircle::Error> {
//!     let best = app.datacircle().best_plans("email-finder", Some(3)).await?;
//!     for plan in best.plans {
//!         println!("{}. {} {}", plan.rank.unwrap_or_default(), plan.provider, plan.plan);
//!     }
//!     Ok(())
//! }
//! ```
#![warn(missing_docs)]

use std::time::Duration;

use serde::Deserialize;
use tauri::{
    Manager, Runtime,
    plugin::{self, TauriPlugin},
};

mod client;
mod commands;
mod error;
mod types;

pub use client::{BASE_URL, ClientBuilder, Datacircle};
pub use error::Error;
pub use reqwest::{StatusCode, Url};
pub use types::{Api, BestPlans, Plan, PlanSearch, Provider, ProviderApi, ProviderPlans, Search, Sort, TopPlan};

/// The plugin's settings in `tauri.conf.json`, `plugins.datacircle`, each optional:
/// `{"baseUrl": "https://api.datacircle.dev/v1", "timeout": 30}`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct Config {
    /// The API's address, [`BASE_URL`] when not set.
    pub base_url: Option<String>,
    /// Bounds each call, a 429's wait included, in seconds. None when not set.
    pub timeout: Option<u64>,
}

/// Gives the plugin's client from the app, an app handle, a window or a webview: `app.datacircle()`.
pub trait DatacircleExt<R: Runtime> {
    /// The plugin's client.
    fn datacircle(&self) -> &Datacircle;
}

impl<R: Runtime, T: Manager<R>> DatacircleExt<R> for T {
    fn datacircle(&self) -> &Datacircle {
        self.state::<Datacircle>().inner()
    }
}

/// The plugin, its client set by `tauri.conf.json` or calling the API itself.
pub fn init<R: Runtime>() -> TauriPlugin<R, Option<Config>> {
    Builder::new().build()
}

/// Sets up the plugin with a client of yours.
#[derive(Debug, Default)]
pub struct Builder {
    client: Option<Datacircle>,
}

impl Builder {
    /// The plugin as [`init`] gives it.
    pub fn new() -> Self {
        Self::default()
    }

    /// The client its commands and `app.datacircle()` use, in place of `tauri.conf.json`'s.
    pub fn client(mut self, client: Datacircle) -> Self {
        self.client = Some(client);
        self
    }

    /// The plugin.
    pub fn build<R: Runtime>(self) -> TauriPlugin<R, Option<Config>> {
        plugin::Builder::<R, Option<Config>>::new("datacircle")
            .invoke_handler(tauri::generate_handler![
                commands::list_apis,
                commands::best_plans,
                commands::search_plans,
                commands::provider
            ])
            .setup(move |app, api| {
                let client = match self.client {
                    Some(client) => client,
                    None => configured(api.config().clone().unwrap_or_default())?,
                };
                app.manage(client);
                Ok(())
            })
            .build()
    }
}

fn configured(config: Config) -> Result<Datacircle, String> {
    let mut client = Datacircle::builder();
    if let Some(base) = config.base_url {
        let base = Url::parse(&base).map_err(|error| format!("plugins.datacircle.baseUrl: {error}: {base}"))?;
        client = client.base_url(base);
    }
    if let Some(seconds) = config.timeout {
        client = client.timeout(Duration::from_secs(seconds));
    }
    Ok(client.build())
}
