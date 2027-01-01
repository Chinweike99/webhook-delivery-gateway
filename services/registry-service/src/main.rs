use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};

use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::env;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    db: PgPool,
}

#[derive(Deserialize)]
struct CreateEndpoint {
    name: String,
    target_url: String,
    max_retries: Option<i32>,
}

#[derive(Serialize, sqlx::FromRow)]
struct WebhookEndpoint {
    id: Uuid,
    name: String,
    target_url: String,
    max_retries: i32,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let db_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let port = env::var("PORT").unwrap_or_else(|_| "8081".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await
        .expect("Failed to connect to Postgres");

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS endpoints (
            id UUID PRIMARY KEY,
            name TEXT NOT NULL,
            target_url TEXT NOT NULL,
            max_retries INT NOT NULL DEFAULT 3
        )
        "#,
    )
    .execute(&pool)
    .await
    .expect("Failed to initialize database schema");

    let state = AppState { db: pool };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/endpoints", post(create_endpoint).get(list_endpoints))
        .route("/endpoints/:id", get(get_endpoint))
        .with_state(state);

    let addr = format!("0.0.0.0:{}", port);
    tracing::info!("Registry Service listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health_check(State(state): State<AppState>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}


async fn create_endpoint(
    State(state): State<AppState>,
    Json(payload): Json<CreateEndpoint>,
) -> Result<(StatusCode, Json<WebhookEndpoint>), StatusCode> {
    let id = Uuid::new_v4();
    let retries = payload.max_retries.unwrap_or(3);

    let record = sqlx::query_as::<_, WebhookEndpoint>(
        "INSERT INTO endpoints (id, name, target_url, max_retries) VALUES ($1, $2, $3, $4) RETURNING *",
    )
    .bind(id)
    .bind(payload.name)
    .bind(payload.target_url)
    .bind(retries)
    .fetch_one(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((StatusCode::CREATED, Json(record)))
}


async fn list_endpoints(State(state): State<AppState>) -> Result<Json<Vec<WebhookEndpoint>>, StatusCode> {
    let records = sqlx::query_as::<_, WebhookEndpoint>("SELECT * FROM endpoints")
        .fetch_all(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(records))
}

async fn get_endpoint(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<WebhookEndpoint>, StatusCode> {
    let record = sqlx::query_as::<_, WebhookEndpoint>("SELECT * FROM endpoints WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(record))
}


