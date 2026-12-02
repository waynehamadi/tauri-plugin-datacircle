//! Each command as the webview invokes it, `plugin:datacircle|<command>`, through Tauri's IPC and this app's
//! capabilities, on Tauri's MockRuntime: on a stand-in API, and on the live API with DATACIRCLE_LIVE=1.

#[path = "../../../../tests/common/mod.rs"]
mod common;

use common::{APIS, BEST, LIMIT, NOPE, PLANS, PROVIDER, StandIn};
use serde_json::{Value, json};
use tauri::{
    App, Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};
use tauri_plugin_datacircle::{Datacircle, DatacircleExt};

/// This app, its plugin on this client, and its main window.
fn app(plugin: tauri::plugin::TauriPlugin<MockRuntime, Option<tauri_plugin_datacircle::Config>>) -> App<MockRuntime> {
    mock_builder()
        .plugin(plugin)
        .build(tauri::generate_context!())
        .expect("the app builds")
}

fn main_window(app: &App<MockRuntime>) -> WebviewWindow<MockRuntime> {
    app.get_webview_window("main").unwrap_or_else(|| {
        WebviewWindowBuilder::new(app, "main", Default::default())
            .build()
            .unwrap()
    })
}

/// What `invoke('plugin:datacircle|<command>', args)` gives the webview: the command's JSON, or its error's.
fn invoke(window: &WebviewWindow<MockRuntime>, command: &str, args: Value) -> Result<String, Value> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: format!("plugin:datacircle|{command}"),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        },
    )
    .map(|body| match body {
        tauri::ipc::InvokeResponseBody::Json(json) => json,
        other => panic!("{command}: not JSON: {other:?}"),
    })
}

#[test]
fn commands_on_the_stand_in() {
    let stand_in = tauri::async_runtime::block_on(StandIn::start());
    let app = app(tauri_plugin_datacircle::Builder::new()
        .client(stand_in.client())
        .build());
    let window = main_window(&app);

    // Each answer is the API's JSON as it came, byte for byte.
    assert_eq!(invoke(&window, "list_apis", json!({})).unwrap(), APIS);
    assert_eq!(stand_in.last(), "/v1/apis");

    assert_eq!(
        invoke(&window, "best_plans", json!({"slug": "email-finder", "limit": 3})).unwrap(),
        BEST
    );
    assert_eq!(stand_in.last(), "/v1/apis/email-finder/best?limit=3");
    invoke(&window, "best_plans", json!({"slug": "email-finder"})).unwrap();
    assert_eq!(stand_in.last(), "/v1/apis/email-finder/best");

    let search =
        json!({"search": {"api": "email-finder", "query": "bright data", "sort": "price", "limit": 5, "offset": 2}});
    assert_eq!(invoke(&window, "search_plans", search).unwrap(), PLANS);
    assert_eq!(
        stand_in.last(),
        "/v1/plans?api=email-finder&query=bright+data&sort=price&limit=5&offset=2"
    );
    invoke(&window, "search_plans", json!({"search": {"query": ""}})).unwrap();
    assert_eq!(stand_in.last(), "/v1/plans");
    invoke(&window, "search_plans", json!({})).unwrap();
    assert_eq!(stand_in.last(), "/v1/plans");

    assert_eq!(
        invoke(&window, "provider", json!({"slug": "bright-data"})).unwrap(),
        PROVIDER
    );
    assert_eq!(stand_in.last(), "/v1/providers/bright-data");
    invoke(&window, "provider", json!({"slug": "bright-data", "plans": "best"})).unwrap();
    assert_eq!(stand_in.last(), "/v1/providers/bright-data?plans=best");

    // A slug is one segment of the API's path, whatever it holds.
    let _ = invoke(&window, "best_plans", json!({"slug": "a/b c?d"}));
    assert_eq!(stand_in.last(), "/v1/apis/a%2Fb%20c%3Fd/best");

    // The API's refusals reach the webview in its status and words, its JSON as `answer`.
    let error = invoke(&window, "best_plans", json!({"slug": "nope"})).unwrap_err();
    assert_eq!(
        error,
        json!({
            "status": 404,
            "apiStatus": 404,
            "message": "no API has the slug nope",
            "answer": serde_json::from_str::<Value>(NOPE).unwrap(),
            "retryAfter": null
        })
    );
    let error = invoke(&window, "search_plans", json!({"search": {"limit": 99}})).unwrap_err();
    assert_eq!(
        (&error["status"], &error["answer"]),
        (&json!(400), &serde_json::from_str::<Value>(LIMIT).unwrap())
    );
    let error = invoke(&window, "provider", json!({"slug": "full"})).unwrap_err();
    assert_eq!((&error["status"], &error["retryAfter"]), (&json!(429), &json!("1")));
    let error = invoke(&window, "provider", json!({"slug": "broken"})).unwrap_err();
    assert_eq!(
        error,
        json!({
            "status": 502,
            "apiStatus": 500,
            "message": "datacircle: the API answered 500 Internal Server Error",
            "answer": null,
            "retryAfter": null
        })
    );

    // Arguments Tauri refuses before the call: a missing slug, an unknown sort or key.
    for (command, args) in [
        ("best_plans", json!({})),
        ("search_plans", json!({"search": {"sort": "cheapest"}})),
        ("search_plans", json!({"search": {"provider": "x"}})),
        ("provider", json!({"slug": "bright-data", "plans": "some"})),
    ] {
        let seen = stand_in.seen().len();
        let error = invoke(&window, command, args.clone()).unwrap_err();
        assert!(error.is_string(), "{command} {args}: {error}");
        assert_eq!(stand_in.seen().len(), seen, "{command} {args} made a call");
    }

    // The Rust side's client is the same.
    let best = tauri::async_runtime::block_on(app.datacircle().best_plans("email-finder", Some(2))).unwrap();
    assert_eq!(best.plans[0].provider, "GetProspect");

    for seen in stand_in.seen() {
        assert!(seen.gzipped, "{seen:?} asked no gzip");
        assert_eq!(
            seen.user_agent.as_deref(),
            Some(concat!("tauri-plugin-datacircle/", env!("CARGO_PKG_VERSION")))
        );
    }
}

#[test]
fn a_window_the_capability_leaves_out_is_refused() {
    let stand_in = tauri::async_runtime::block_on(StandIn::start());
    let app = app(tauri_plugin_datacircle::Builder::new()
        .client(stand_in.client())
        .build());
    let other = WebviewWindowBuilder::new(&app, "other", Default::default())
        .build()
        .unwrap();
    let error = invoke(&other, "list_apis", json!({})).unwrap_err();
    assert!(error.as_str().unwrap().contains("not allowed"), "{error}");
    assert!(stand_in.seen().is_empty());
}

#[test]
fn the_config_sets_the_client() {
    let stand_in = tauri::async_runtime::block_on(StandIn::start());
    let mut context = tauri::generate_context!();
    context.config_mut().plugins.0.insert(
        "datacircle".into(),
        json!({"baseUrl": stand_in.base.as_str(), "timeout": 1}),
    );
    let app = mock_builder()
        .plugin(tauri_plugin_datacircle::init())
        .build(context)
        .unwrap();
    let window = main_window(&app);
    assert_eq!(invoke(&window, "list_apis", json!({})).unwrap(), APIS);
    let error = invoke(&window, "provider", json!({"slug": "slow"})).unwrap_err();
    assert_eq!((&error["status"], &error["apiStatus"]), (&json!(504), &Value::Null));

    let mut context = tauri::generate_context!();
    context
        .config_mut()
        .plugins
        .0
        .insert("datacircle".into(), json!({"baseUrl": "not a url"}));
    let error = mock_builder()
        .plugin(tauri_plugin_datacircle::init())
        .build(context)
        .map(|_| ())
        .unwrap_err();
    assert!(error.to_string().contains("plugins.datacircle.baseUrl"), "{error}");
}

#[test]
fn commands_on_the_live_api() {
    if std::env::var("DATACIRCLE_LIVE").as_deref() != Ok("1") {
        eprintln!("DATACIRCLE_LIVE=1 runs the live calls");
        return;
    }
    let app = app(tauri_plugin_datacircle::init());
    let window = main_window(&app);
    let parse = |json: String| serde_json::from_str::<Value>(&json).unwrap();

    let apis = parse(invoke(&window, "list_apis", json!({})).unwrap());
    let apis = apis.as_array().unwrap();
    let finder = apis.iter().find(|api| api["slug"] == "email-finder").unwrap();
    println!(
        "{} APIs; email-finder: {} plans, best {}",
        apis.len(),
        finder["plans"],
        finder["best"]
    );
    assert!(apis.len() > 100 && finder["best"].is_object());

    let answer = invoke(&window, "best_plans", json!({"slug": "email-finder", "limit": 3})).unwrap();
    // The API's JSON as it came, its keys in their order: the same bytes as the client's raw call.
    let raw =
        tauri::async_runtime::block_on(Datacircle::new().raw("/apis/email-finder/best", &[("limit", "3")])).unwrap();
    assert_eq!(answer.as_bytes(), &raw[..]);
    let best = parse(answer);
    let plans = best["plans"].as_array().unwrap();
    for plan in plans {
        println!(
            "{}. {} {}: {}/100, ${} per 1,000 {}",
            plan["rank"], plan["provider"], plan["plan"], plan["score"], plan["perThousand"], plan["page"]
        );
    }
    assert_eq!((plans.len(), &plans[0]["rank"]), (3, &json!(1)));
    assert!(plans[0].as_object().unwrap().len() > 50);

    let search = json!({"search": {"api": "email-finder", "sort": "price", "limit": 5}});
    let cheapest = parse(invoke(&window, "search_plans", search).unwrap());
    let prices: Vec<f64> = cheapest["plans"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|plan| plan["perThousand"].as_f64())
        .collect();
    println!("{} email-finder plans, cheapest first: {prices:?}", cheapest["total"]);
    assert!(prices.windows(2).all(|pair| pair[0] <= pair[1]), "{prices:?}");
    let found = parse(
        invoke(
            &window,
            "search_plans",
            json!({"search": {"query": "bright data", "limit": 2, "offset": 1}}),
        )
        .unwrap(),
    );
    assert_eq!(found["offset"], 1);
    assert!(
        found["plans"]
            .as_array()
            .unwrap()
            .iter()
            .all(|plan| plan["provider"] == "Bright Data")
    );

    let provider = parse(invoke(&window, "provider", json!({"slug": "bright-data", "plans": "best"})).unwrap());
    let its = provider["apis"].as_array().unwrap();
    println!("{} on {} APIs", provider["provider"], its.len());
    assert!(its.len() > 10 && its.iter().all(|api| api["plans"].as_array().unwrap().len() == 1));
    let counts = parse(invoke(&window, "provider", json!({"slug": "bright-data", "plans": "none"})).unwrap());
    assert!(
        counts["apis"]
            .as_array()
            .unwrap()
            .iter()
            .all(|api| api.get("plans").is_none())
    );

    let error = invoke(&window, "best_plans", json!({"slug": "nope"})).unwrap_err();
    assert_eq!(
        (&error["status"], &error["message"]),
        (&json!(404), &json!("no API has the slug nope"))
    );
    assert!(error["answer"]["slugs"].as_array().unwrap().len() > 100);
    let error = invoke(&window, "search_plans", json!({"search": {"limit": 99}})).unwrap_err();
    assert_eq!(error["status"], 400);
    let error = invoke(&window, "provider", json!({"slug": "nope"})).unwrap_err();
    assert_eq!(error["status"], 404);

    let client: &Datacircle = app.datacircle();
    let best = tauri::async_runtime::block_on(client.best_plans("email-finder", Some(1))).unwrap();
    assert_eq!(best.plans[0].page, plans[0]["page"].as_str().unwrap());
}
