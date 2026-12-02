# Datacircle for Tauri

Find the best GTM APIs. We benchmark all the GTM APIs and we put the results on our website.

Our website: https://datacircle.dev

This Tauri 2 plugin calls Datacircle's open API, https://api.datacircle.dev/v1, from your app. Your webview calls four functions from `@datacircle/tauri-plugin`. The plugin makes each call from the Rust side of your app. Your Rust code gets a client too. You need no key and no account.

| Function | Rust | Answer | Call |
| --- | --- | --- | --- |
| `listApis()` | `list_apis()` | Every GTM API on Datacircle, with the API's slug, number of plans, number of providers and best plan | `GET /apis` |
| `bestPlans(slug, limit)` | `best_plans(slug, limit)` | One API's plans, sorted by score out of 100, best first. Each plan comes with a rank and a price per 1,000 calls | `GET /apis/{slug}/best` |
| `searchPlans(search)` | `search_plans(&search)` | Plans that match a provider or plan name, on all APIs or on one API. You can sort them by score, provider or price | `GET /plans` |
| `provider(slug, plans)` | `provider(slug, plans)` | The APIs a provider sells, and the provider's rank on each API | `GET /providers/{slug}` |

## Install

In the `src-tauri` folder of your app:

```sh
cargo add tauri-plugin-datacircle --git https://github.com/waynehamadi/tauri-plugin-datacircle --tag v0.1.0
```

In your frontend folder:

```sh
npm install @datacircle/tauri-plugin
```

The plugin needs Tauri 2 and Rust 1.92 or later.

Add the plugin to your app in `src-tauri/src/lib.rs`:

```rust
tauri::Builder::default()
    .plugin(tauri_plugin_datacircle::init())
```

Give your app permission to call the plugin. Put this in `src-tauri/capabilities/default.json`:

```json
{
  "permissions": ["core:default", "datacircle:default"]
}
```

## Call the API from the webview

```js
import { bestPlans, listApis, provider, searchPlans } from '@datacircle/tauri-plugin'

const apis = await listApis()
const best = await bestPlans('email-finder', 3)
for (const plan of best.plans) {
  console.log(`${plan.rank}. ${plan.provider} ${plan.plan}: ${plan.score}/100, $${plan.perThousand} per 1,000`)
}
const cheapest = await searchPlans({ api: 'email-finder', sort: 'price', limit: 5 })
const bright = await provider('bright-data', 'best')
```

Each answer is the JSON of the API, unchanged. A plan holds about 90 keys, such as provider, plan, rank, score and price per 1,000. One key holds the plan's page on datacircle.dev. We explain each key at https://datacircle.dev/fields. The TypeScript types name the main keys.

`searchPlans` takes `api`, `query`, `sort` (`score`, `provider` or `price`), `limit` (1 to 50) and `offset`. Each one is optional. `provider` takes a provider slug first. The second argument is `all`, `best` or `none`: the plans to return for each API.

## Call the API from Rust

```rust
use tauri_plugin_datacircle::{DatacircleExt, Search, Sort};

#[tauri::command]
async fn cheapest(app: tauri::AppHandle) -> Result<Vec<String>, tauri_plugin_datacircle::Error> {
    let search = Search::new().api("email-finder").sort(Sort::Price).limit(5);
    let found = app.datacircle().search_plans(&search).await?;
    Ok(found.plans.iter().map(|plan| format!("{} {}", plan.provider, plan.plan)).collect())
}
```

`app.datacircle()` gives the plugin client. The client also has `list_apis()`, `best_plans(slug, limit)` and `provider(slug, plans)`. Each `Plan` has fields like `provider`, `plan`, `rank` and `score`. `plan.raw` holds every key from the API answer. `raw(path, query)` gives the raw JSON of any call.

The client asks for gzip. Some answers pass 10 MB. On a 429, the client waits once for the time in the `Retry-After` header.

## Settings

Each setting in `src-tauri/tauri.conf.json` is optional:

```json
{
  "plugins": {
    "datacircle": { "timeout": 30 }
  }
}
```

`timeout` limits each call, in seconds. `baseUrl` sets the API address. To set up the client in code, pass your own client to the builder:

```rust
use std::time::Duration;
use tauri_plugin_datacircle::{Builder, Datacircle};

let client = Datacircle::builder().timeout(Duration::from_secs(20)).build();
tauri::Builder::default().plugin(Builder::new().client(client).build())
```

## Errors

A failed call throws a `DatacircleError`. `status` holds the API's status code on a refusal, as 404 for an unknown slug. `message` holds the API's error message. `answer` holds the API's JSON reply. On a 404 for an unknown slug, `answer.slugs` lists every known slug. The status is 502 on an API failure. The status is 504 on a timeout. In Rust, a failed call returns an `Error`, with `status()`, `message()` and `answer()`.

```js
import { bestPlans, DatacircleError } from '@datacircle/tauri-plugin'

try {
  await bestPlans('nope')
} catch (error) {
  if (error instanceof DatacircleError) console.log(error.status, error.message, error.answer?.slugs)
}
```

## Permissions

`datacircle:default` allows all four calls. Each call has one permission: `datacircle:allow-list-apis`, `datacircle:allow-best-plans`, `datacircle:allow-search-plans` and `datacircle:allow-provider`. Each allow permission has a matching deny permission, for example `datacircle:deny-provider`. The full list is in [permissions/autogenerated/reference.md](permissions/autogenerated/reference.md).

## TLS

The calls use rustls. To use the TLS of your system instead, add the crate with `--no-default-features --features native-tls`.

## Example

[examples/tauri-app](examples/tauri-app) shows the best plans of each API and a plan search.

## Links

- Our website: https://datacircle.dev
- The API: https://api.datacircle.dev/v1
- The spec of the API: https://api.datacircle.dev/v1/openapi.json
- License: MIT
