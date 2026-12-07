![Laravel Rust Optimizely](banners/laravel-rust-optimizely.png)

# Laravel Rust Optimizely

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-optimizely?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-optimizely/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-optimizely/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-optimizely/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-optimizely?style=flat-square)](LICENSE.md)

[Optimizely](https://www.optimizely.com/) REST API v2 client for [Laravel for Rust](https://laravel.com/rust): projects, experiments and results, campaigns, audiences, events and pages.

Rust port of [jeffersongoncalves/laravel-optimizely](https://github.com/jeffersongoncalves/laravel-optimizely). The resource objects are flattened into methods, and `project(id)` gives a client for another project instead of a per-call project argument.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-optimizely = { git = "https://github.com/jeffersongoncalves/laravel-rust-optimizely" }
```

```rust
providers.add(laravel_rust_optimizely::OptimizelyServiceProvider);
```

| Env | Default | |
|---|---|---|
| `OPTIMIZELY_API_KEY` | empty | Personal access token (bearer) |
| `OPTIMIZELY_PROJECT_ID` | unset | Default project |
| `OPTIMIZELY_DEFAULT_PER_PAGE` | `25` | |
| `OPTIMIZELY_BASE_URL` | `https://api.optimizely.com/v2` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_optimizely::{Optimizely, Page};

async fn experiments(optimizely: Inject<Optimizely>) -> laravel::Result<()> {
    let running = optimizely.experiments(Some("running"), Page::default()).await?;
    let created = optimizely.create_experiment("Hero copy", "a/b", Some(5000)).await?;
    let results = optimizely.experiment_results(123, Some("2026-12-01T00:00:00Z"), None).await?;
    let other = optimizely.project(456).audiences(Page { page: 2, per_page: Some(50) }).await?;
    Ok(())
}
```

| Call | |
|---|---|
| `projects(page)`, `get_project(id)`, `create_project(name, platform)`, `update_project(id, attrs)` | |
| `experiments(status, page)`, `experiment(id)`, `create_experiment(name, type, traffic)`, `update_experiment`, `archive_experiment`, `experiment_results(id, start, end)` | project-scoped |
| `campaigns(page)`, `campaign(id)`, `campaign_results(id)` | project-scoped |
| `audiences(page)`, `audience(id)`, `events(page)`, `pages(page)` | project-scoped |

Every call returns the API's JSON as `serde_json::Value`; `get/post/patch/delete` reach any other endpoint.

## Errors

`Result<Value, OptimizelyError>`: `InvalidArgument` (no project id, empty name; nothing was sent), `Api { status, message, body }`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
