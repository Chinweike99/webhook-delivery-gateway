# Webhook Delivery & Retry Gateway

A production-hardened, containerized microservices system built with **Rust**, **Nginx**, **PostgreSQL**, and **MongoDB**, automated with **GitHub Actions + Trivy**, and provisioned on **AWS (EC2 + ECR)** using **Terraform**.

---

## Architecture Overview

The system separates administrative configuration (**Control Plane**) from high-throughput event ingestion (**Data Plane**) behind an **Nginx** edge reverse proxy:

```text
                  [ External Clients / Producers ]
                                 │
                                 ▼ (Port 80)
                    [ Nginx Edge API Gateway ]
                     /                      \
   /api/v1/endpoints/                        \ /api/v1/events/
                   ▼                          ▼
     [ registry-service ]              [ delivery-service ] (x2 Replicas)
              │                            │          │
              ▼                            │          ▼
        [ PostgreSQL ] ◄───────────────────┘    [ MongoDB ]
         (backend_net)       (Internal HTTP)     (backend_net)
```

### Core Engineering & DevOps Highlights
* **Polyglot Microservices (Rust / Axum):**
  * `registry-service` (Control Plane): Manages webhook target URLs and retry policies in **PostgreSQL**.
  * `delivery-service` (Data Plane): Ingests arbitrary JSON payloads, executes outbound HTTP deliveries with backoff retries, and persists delivery audit trails in **MongoDB**.
* **Hardened Multi-Stage Docker Builds:** Compiles Rust binaries with Cargo dependency layer caching (`builder` stage) into minimal `debian:bookworm-slim` runtime images running as a non-root user (`appuser`).
* **Zero-Trust Docker Networking:** Databases sit on an `internal: true` bridge network (`backend_net`), completely isolated from external traffic and the edge gateway.
* **Nginx Reverse Proxy & Traffic Control:** Handles URI rewriting (`/api/v1/*`), dynamic Docker DNS upstream discovery (`127.0.0.11`), round-robin load balancing across scaled `delivery-service` replicas, and IP-based token-bucket rate limiting (`429 Too Many Requests`).
* **DevSecOps CI/CD Pipeline:** GitHub Actions builds both microservices in parallel via matrix jobs, blocks `CRITICAL` OS/library CVEs using **Trivy**, and pushes immutable SHA-tagged images to **AWS ECR**.
* **Infrastructure as Code (Terraform):** Provisions ECR repositories (with lifecycle cleanup policies), least-privilege EC2 Security Groups, and an IAM Instance Profile so EC2 pulls private ECR images without static AWS keys.

---

## Project Structure

```text
webhook-delivery-gateway/
├── services/
│   ├── registry-service/       # Rust + Postgres microservice & multi-stage Dockerfile
│   └── delivery-service/       # Rust + MongoDB worker & multi-stage Dockerfile
├── gateway/
│   └── nginx.conf              # Reverse proxy, rate limiting & dynamic upstream routing
├── infra/
│   └── main.tf                 # Terraform AWS setup (ECR, EC2, IAM, Security Groups)
├── .github/workflows/
│   └── ci-cd.yml               # Parallel Docker builds, Trivy CVE scan & ECR push
├── docker-compose.yml          # Local development stack
├── docker-compose.prod.yml     # Production stack pulling scanned images from ECR
└── .env.example                # 12-Factor environment configuration template
```

---

## Quick Start (Local)

```bash
# 1. Configure environment variables
cp .env.example .env

# 2. Build and start all 6 containers (Nginx, 2x Delivery workers, Registry, Postgres, Mongo)
docker compose up -d --build

# 3. Verify all services report healthy
docker compose ps
```

---

## API Reference

| Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/health` | Edge gateway health check |
| `POST` | `/api/v1/endpoints` | Register a new target webhook URL & `max_retries` |
| `GET` | `/api/v1/endpoints` | List all registered webhook endpoints |
| `POST` | `/api/v1/events` | Ingest an event payload, trigger delivery/retries, and log to MongoDB |

---

## Deployment & Proof of Work (Screenshots)

### 1. Container Health & Network Isolation (`docker compose ps`)
<!-- Replace with your screenshot showing all 6 containers healthy -->
<img width="971" height="842" alt="image" src="https://github.com/user-attachments/assets/7ae3aa6f-909c-43b8-a2db-f7a48a4360d8" />


### 2. CI/CD Pipeline & Trivy Vulnerability Scan (GitHub Actions)
<!-- Replace with your screenshot showing passing GitHub Actions matrix & Trivy scan -->
![GitHub Actions CI/CD](docs/screenshots/github-actions-trivy.png)

### 3. Nginx Load Balancing Across Replicas (Postman)
<!-- Replace with Postman screenshots showing handled_by_container alternating between replicas -->
![Postman Load Balancing](docs/screenshots/postman-load-balancing.png)

### 4. Retry Engine Handling Downstream Failure (Postman)
<!-- Replace with Postman screenshot showing status: FAILED after max retry attempts -->
![Postman Retry Policy](docs/screenshots/postman-retry-engine.png)
