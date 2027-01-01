use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use mongodb::{Client, Collection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{env, time::Duration};
use tokio::time::sleep;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    logs: Collection<DeliveryRecord>,
    http_client: reqwest::Client,
    registry_url: String,
    instance_id: String,
}

#[derive(Deserialize)]
struct IncomingEvent {
    endpoint_id: Uuid,
    event_type: String,
    payload: Value,
}

#[derive(Deserialize)]
struct EndpointConfig {
    target_url: String,
    max_retries: u32,
}

#[derive(Serialize, Deserialize)]
struct DeliveryRecord {
    event_id: String,
    endpoint_id: String,
    event_type: String,
    payload: Value,
    status: String,
    attempts: u32,
    handled_by_container: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let mongo_uri = env::var("MONGO_URI").expect("MONGO_URI must be set");
    let registry_url = env::var("REGISTRY_URL").expect("REGISTRY_URL must be set");
    let port = env::var("PORT").unwrap_or_else(|_| "8082".to_string());
    let instance_id = env::var("HOSTNAME").unwrap_or_else(|_| "local-dev".to_string());

    let client = Client::with_uri_str(&mongo_uri)
        .await
        .expect("Failed to create MongoDB client");
    let db = client.database("webhook_logs");
    let logs = db.collection::<DeliveryRecord>("deliveries");

    let state = AppState {
        logs,
        http_client: reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap(),
        registry_url,
        instance_id,
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/events", post(ingest_event))
        .with_state(state.clone());

    let addr = format!("0.0.0.0:{}", port);
    tracing::info!("Delivery Service ({}) listening on {}", state.instance_id, addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health_check() -> StatusCode {
    StatusCode::OK
}

async fn ingest_event(
    State(state): State<AppState>,
    Json(event): Json<IncomingEvent>,
) -> Result<(StatusCode, Json<DeliveryRecord>), StatusCode> {
    let event_id = Uuid::new_v4().to_string();

    let lookup_url = format!("{}/endpoints/{}", state.registry_url, event.endpoint_id);
    let config: EndpointConfig = state
        .http_client
        .get(&lookup_url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!("Failed to reach registry-service: {}", e);
            StatusCode::BAD_GATEWAY
        })?
        .json()
        .await
        .map_err(|_| StatusCode::NOT_FOUND)?;

    let mut attempts = 0;
    let mut delivered = false;

    while attempts <= config.max_retries {
        attempts += 1;
        tracing::info!(
            "Event {} -> Attempt {}/{} to {}",
            event_id,
            attempts,
            config.max_retries + 1,
            config.target_url
        );

        let res = state
            .http_client
            .post(&config.target_url)
            .json(&event.payload)
            .send()
            .await;

        if let Ok(resp) = res {
            if resp.status().is_success() {
                delivered = true;
                break;
            }
        }

        if attempts <= config.max_retries {
            sleep(Duration::from_millis(500 * attempts as u64)).await;
        }
    }

    let record = DeliveryRecord {
        event_id,
        endpoint_id: event.endpoint_id.to_string(),
        event_type: event.event_type,
        payload: event.payload,
        status: if delivered { "DELIVERED".into() } else { "FAILED".into() },
        attempts,
        handled_by_container: state.instance_id.clone(),
    };

    state
        .logs
        .insert_one(&record)
        .await
        .map_err(|e| {
            tracing::error!("MongoDB insert error: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    Ok((StatusCode::ACCEPTED, Json(record)))
}
