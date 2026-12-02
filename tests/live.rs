//! Each call of the client on the live API. Runs with DATACIRCLE_LIVE=1 only. The commands' own live test, through
//! the webview's IPC, is examples/tauri-app/src-tauri/tests/ipc.rs.

use serde_json::Value;
use tauri_plugin_datacircle::{Datacircle, ProviderPlans, Search, Sort};

fn live() -> bool {
    let on = std::env::var("DATACIRCLE_LIVE").is_ok_and(|value| value == "1");
    if !on {
        eprintln!("DATACIRCLE_LIVE=1 runs the live calls");
    }
    on
}

#[tokio::test]
async fn client() {
    if !live() {
        return;
    }
    let datacircle = Datacircle::new();

    let apis = datacircle.list_apis().await.unwrap();
    let finder = apis
        .iter()
        .find(|api| api.slug == "email-finder")
        .expect("email-finder");
    println!(
        "{} APIs; email-finder: {} plans, best {:?}",
        apis.len(),
        finder.plans,
        finder.best
    );
    assert!(apis.len() > 100 && finder.plans > 100 && finder.best.is_some());

    let best = datacircle.best_plans("email-finder", Some(3)).await.unwrap();
    for plan in &best.plans {
        println!(
            "{:?}. {} {}: {:?}/100, ${:?} per 1,000 {}",
            plan.rank, plan.provider, plan.plan, plan.score, plan.per_thousand, plan.page
        );
    }
    assert_eq!(best.plans.len(), 3);
    assert_eq!(best.plans[0].rank, Some(1));
    assert!(best.plans[0].score.is_some() && best.plans[0].raw.len() > 50);
    assert!(best.plans[0].page.starts_with("https://datacircle.dev/"));

    let search = Search::new().api("email-finder").sort(Sort::Price).limit(5);
    let cheapest = datacircle.search_plans(&search).await.unwrap();
    println!(
        "{} email-finder plans; cheapest {:?}",
        cheapest.total, cheapest.plans[0].per_thousand
    );
    assert_eq!(cheapest.plans.len(), 5);
    assert!(cheapest.sheet_page.is_some());
    let prices: Vec<f64> = cheapest.plans.iter().filter_map(|plan| plan.per_thousand).collect();
    assert!(prices.windows(2).all(|pair| pair[0] <= pair[1]), "{prices:?}");
    let found = datacircle
        .search_plans(&Search::new().query("bright data").limit(2).offset(1))
        .await
        .unwrap();
    assert_eq!((found.offset, found.plans.len()), (1, 2));
    assert!(
        found.plans.iter().all(|plan| plan.provider == "Bright Data"),
        "{:?}",
        found.plans
    );

    let provider = datacircle.provider("bright-data", ProviderPlans::Best).await.unwrap();
    println!("{} on {} APIs", provider.provider, provider.apis.len());
    assert!(provider.apis.len() > 10);
    assert!(
        provider
            .apis
            .iter()
            .all(|api| api.plans.len() == 1 && api.plan_count >= 1)
    );
    let whole = datacircle.provider("bright-data", ProviderPlans::All).await.unwrap();
    assert!(whole.apis.iter().map(|api| api.plans.len()).sum::<usize>() > provider.apis.len());
    let counts = datacircle.provider("bright-data", ProviderPlans::None).await.unwrap();
    assert!(counts.apis.iter().all(|api| api.plans.is_empty()));

    let raw = datacircle
        .raw("/apis/email-finder/best", &[("limit", "1")])
        .await
        .unwrap();
    let raw: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(raw["plans"].as_array().unwrap().len(), 1);

    let error = datacircle.best_plans("nope", None).await.unwrap_err();
    assert_eq!(
        (error.status().as_u16(), error.message()),
        (404, "no API has the slug nope")
    );
    let body: Value = serde_json::from_slice(error.body().unwrap()).unwrap();
    assert!(body["slugs"].as_array().unwrap().len() > 100);
    let error = datacircle.search_plans(&Search::new().limit(99)).await.unwrap_err();
    assert_eq!(
        (error.status().as_u16(), error.message()),
        (400, "limit must be 1 or more and 50 or less")
    );
    let error = datacircle.provider("nope", ProviderPlans::All).await.unwrap_err();
    assert_eq!(error.status().as_u16(), 404);
    println!("{}", error.message());
}
