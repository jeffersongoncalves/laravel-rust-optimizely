use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_optimizely::{Optimizely, OptimizelyConfig, OptimizelyError, Page};
use serde_json::{Value, json};

fn optimizely(project: Option<u64>) -> Optimizely {
    Optimizely::new(OptimizelyConfig {
        api_key: "tok".into(),
        project_id: project,
        ..OptimizelyConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "id": 9 }));
            let optimizely = optimizely(Some(100));
            optimizely.experiments(Some("running"), Page::default()).await?;
            optimizely.project(200).create_experiment("Hero copy", "a/b", Some(5000)).await?;
            optimizely.archive_experiment(9).await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.optimizely.com/v2/experiments?page=1&per_page=25&project_id=100&status=running"
            );
            assert_eq!(sent[0].header("authorization"), Some("Bearer tok"));
            assert_eq!(
                sent[1].json::<Value>().unwrap(),
                json!({ "project_id": 200, "name": "Hero copy", "type": "a/b", "status": "not_started", "traffic_allocation": 5000 })
            );
            assert_eq!(sent[2].method(), "PATCH");
            assert_eq!(sent[2].json::<Value>().unwrap(), json!({ "status": "archived" }));
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(403)
                    .json(json!({ "message": "You do not have permission" })),
            );
            assert!(matches!(
                optimizely(None).events(Page::default()).await,
                Err(OptimizelyError::InvalidArgument(_))
            ));
            assert!(matches!(
                optimizely(Some(1)).create_project(" ", None).await,
                Err(OptimizelyError::InvalidArgument(_))
            ));
            match optimizely(None).projects(Page::default()).await {
                Err(OptimizelyError::Api {
                    status, message, ..
                }) => {
                    assert_eq!(
                        (status, message.as_str()),
                        (403, "You do not have permission")
                    );
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
