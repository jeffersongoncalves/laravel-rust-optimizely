//! Optimizely REST API v2 client for Laravel for Rust: projects, experiments and results,
//! campaigns, audiences, events and pages.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

/// Package config, read from `OPTIMIZELY_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizelyConfig {
    /// Personal access token, `OPTIMIZELY_API_KEY`.
    pub api_key: String,
    /// `OPTIMIZELY_BASE_URL`, default `https://api.optimizely.com/v2`.
    pub base_url: String,
    /// Default project, `OPTIMIZELY_PROJECT_ID`.
    pub project_id: Option<u64>,
    /// `OPTIMIZELY_DEFAULT_PER_PAGE`, default 25.
    pub default_per_page: u32,
}

impl Default for OptimizelyConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: "https://api.optimizely.com/v2".into(),
            project_id: None,
            default_per_page: 25,
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum OptimizelyError {
    /// No project id given or configured, or an empty name; nothing was sent.
    InvalidArgument(&'static str),
    /// Optimizely refused the call: its `message`, `error` or first error message, the HTTP
    /// status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for OptimizelyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => f.write_str(message),
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Optimizely request failed: {error}"),
        }
    }
}

impl std::error::Error for OptimizelyError {}

pub type Result<T> = std::result::Result<T, OptimizelyError>;

/// Paging: `page` (default 1) and `per_page` (default from config).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    pub page: u32,
    pub per_page: Option<u32>,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            page: 1,
            per_page: None,
        }
    }
}

fn named(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        Err(OptimizelyError::InvalidArgument(
            "The \"name\" argument must not be empty.",
        ))
    } else {
        Ok(())
    }
}

/// Optimizely REST API v2 client.
#[derive(Debug, Clone, Default)]
pub struct Optimizely {
    config: OptimizelyConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Optimizely {
    #[must_use]
    pub fn new(config: OptimizelyConfig) -> Self {
        Self { config }
    }

    /// A client for another project.
    #[must_use]
    pub fn project(&self, id: u64) -> Self {
        let mut config = self.config.clone();
        config.project_id = Some(id);
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let pending = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .token(&self.config.api_key)
            .accept_json();
        let response = request(pending)
            .send()
            .await
            .map_err(OptimizelyError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .or_else(|| body["errors"][0]["message"].as_str())
                .map_or_else(
                    || format!("Optimizely API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(OptimizelyError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Vec<(&str, String)>) -> Result<Value> {
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.patch(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.send(|r| r.delete(path)).await
    }

    fn project_id(&self) -> Result<u64> {
        self.config
            .project_id
            .ok_or(OptimizelyError::InvalidArgument(
                "A project id is required. Use .project(id) or set OPTIMIZELY_PROJECT_ID.",
            ))
    }

    fn paging(&self, page: Page) -> Vec<(&'static str, String)> {
        vec![
            ("page", page.page.to_string()),
            (
                "per_page",
                page.per_page
                    .unwrap_or(self.config.default_per_page)
                    .to_string(),
            ),
        ]
    }

    /// A project-scoped listing.
    async fn scoped(
        &self,
        path: &str,
        page: Page,
        extra: Option<(&'static str, String)>,
    ) -> Result<Value> {
        let mut query = self.paging(page);
        query.push(("project_id", self.project_id()?.to_string()));
        query.extend(extra);
        self.get(path, query).await
    }

    pub async fn projects(&self, page: Page) -> Result<Value> {
        self.get("/projects", self.paging(page)).await
    }

    pub async fn get_project(&self, id: u64) -> Result<Value> {
        self.get(&format!("/projects/{id}"), Vec::new()).await
    }

    /// `platform`: `web`, `custom`, ...
    pub async fn create_project(&self, name: &str, platform: Option<&str>) -> Result<Value> {
        named(name)?;
        let mut body = json!({ "name": name });
        if let Some(platform) = platform {
            body["platform"] = json!(platform);
        }
        self.post("/projects", body).await
    }

    pub async fn update_project(&self, id: u64, attributes: Value) -> Result<Value> {
        self.patch(&format!("/projects/{id}"), attributes).await
    }

    /// Experiments of the project, optionally of one `status`.
    pub async fn experiments(&self, status: Option<&str>, page: Page) -> Result<Value> {
        self.scoped(
            "/experiments",
            page,
            status.map(|s| ("status", s.to_owned())),
        )
        .await
    }

    pub async fn experiment(&self, id: u64) -> Result<Value> {
        self.get(&format!("/experiments/{id}"), Vec::new()).await
    }

    /// A `not_started` experiment; `kind` is `a/b`, `multivariate`, ...
    pub async fn create_experiment(
        &self,
        name: &str,
        kind: &str,
        traffic_allocation: Option<u32>,
    ) -> Result<Value> {
        named(name)?;
        let mut body = json!({
            "project_id": self.project_id()?,
            "name": name,
            "type": kind,
            "status": "not_started",
        });
        if let Some(allocation) = traffic_allocation {
            body["traffic_allocation"] = json!(allocation);
        }
        self.post("/experiments", body).await
    }

    pub async fn update_experiment(&self, id: u64, attributes: Value) -> Result<Value> {
        self.patch(&format!("/experiments/{id}"), attributes).await
    }

    pub async fn archive_experiment(&self, id: u64) -> Result<Value> {
        self.update_experiment(id, json!({ "status": "archived" }))
            .await
    }

    /// Results, optionally between two ISO 8601 times.
    pub async fn experiment_results(
        &self,
        id: u64,
        start_time: Option<&str>,
        end_time: Option<&str>,
    ) -> Result<Value> {
        let query = [("start_time", start_time), ("end_time", end_time)]
            .into_iter()
            .filter_map(|(k, v)| Some((k, v?.to_owned())))
            .collect();
        self.get(&format!("/experiments/{id}/results"), query).await
    }

    pub async fn campaigns(&self, page: Page) -> Result<Value> {
        self.scoped("/campaigns", page, None).await
    }

    pub async fn campaign(&self, id: u64) -> Result<Value> {
        self.get(&format!("/campaigns/{id}"), Vec::new()).await
    }

    pub async fn campaign_results(&self, id: u64) -> Result<Value> {
        self.get(&format!("/campaigns/{id}/results"), Vec::new())
            .await
    }

    pub async fn audiences(&self, page: Page) -> Result<Value> {
        self.scoped("/audiences", page, None).await
    }

    pub async fn audience(&self, id: u64) -> Result<Value> {
        self.get(&format!("/audiences/{id}"), Vec::new()).await
    }

    pub async fn events(&self, page: Page) -> Result<Value> {
        self.scoped("/events", page, None).await
    }

    pub async fn pages(&self, page: Page) -> Result<Value> {
        self.scoped("/pages", page, None).await
    }
}

/// Reads `OPTIMIZELY_*` and registers a shared [`Optimizely`] (`Inject<Optimizely>`).
pub struct OptimizelyServiceProvider;

impl ServiceProvider for OptimizelyServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = OptimizelyConfig::default();
        config.set(OptimizelyConfig {
            api_key: env.get("OPTIMIZELY_API_KEY").unwrap_or_default(),
            base_url: env
                .get::<String>("OPTIMIZELY_BASE_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.base_url),
            project_id: env.get("OPTIMIZELY_PROJECT_ID"),
            default_per_page: env
                .get("OPTIMIZELY_DEFAULT_PER_PAGE")
                .unwrap_or(defaults.default_per_page),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<OptimizelyConfig>().clone();
        app.instance(Optimizely::new(config));
    }
}
