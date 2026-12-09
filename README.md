<div align="center">

# Inzibat

**A lightweight HTTP mock server for microservices testing and development.**

Stop waiting for downstream services. Define mock responses in JSON, YAML, or TOML and start testing in seconds.

[![Crates.io](https://img.shields.io/crates/v/inzibat.svg)](https://crates.io/crates/inzibat)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-2024+-orange.svg)](https://www.rust-lang.org)

</div>

---

Inzibat *(from Turkish, meaning "Military Police")* is a small, fully-customizable mock service for use as a lightweight HTTP mock server. It reads simple configuration files and serves mock responses, allowing teams to simulate downstream services during development and integration testing.

## Features

- **Multi-format config** — Define routes in JSON, YAML, or TOML
- **Mock & proxy modes** — Return static responses or forward requests to real services
- **Request recording** — Capture live traffic and export it as reusable mock configs
- **Circuit breaker** — Per-route and global circuit breaker with configurable thresholds
- **Interactive route creation** — `inzibat create` walks you through building a route
- **JSON Schema** — Full autocomplete and validation in your editor
- **Health check endpoint** — Optional `GET /health` route for orchestration
- **Zero dependencies on external services** — Single binary, no runtime requirements

## Table of Contents

- [Installation](#installation)
- [Quick Start](#quick-start)
- [Usage](#usage)
- [Configuration](#configuration)
  - [Mock Route](#mock-route)
  - [Proxy Route](#proxy-route)
  - [Circuit Breaker](#circuit-breaker)
  - [Full Reference](#configuration-reference)
- [CLI Reference](#cli-reference)
- [Request Recording](#request-recording)
- [Examples](#examples)
- [Contributing](#contributing)
- [License](#license)

## Installation

### From source

```bash
cargo install --path .
```

### Build locally

```bash
git clone https://github.com/lynicis/inzibat-rs.git
cd inzibat-rs
cargo build --release
```

The binary will be at `target/release/inzibat`.

## Quick Start

1. Create a config file `inzibat.json`:

```json
{
  "$schema": "./examples/inzibat.schema.json",
  "serverPort": 8080,
  "routes": [
    {
      "method": "GET",
      "path": "/api/hello",
      "fakeResponse": {
        "statusCode": 200,
        "headers": { "Content-Type": "application/json" },
        "body": { "message": "Hello, World!" }
      }
    }
  ]
}
```

2. Start the server:

```bash
inzibat start
```

3. Test it:

```bash
curl http://localhost:8080/api/hello
# {"message":"Hello, World!"}
```

Or use the interactive route creator:

```bash
inzibat create
```

## Usage

### Start the server

```bash
# Uses inzibat.json in the current directory by default
inzibat start

# Specify a config file
inzibat start --config my-service.json

# Use the global config (~/.inzibat.config.json)
inzibat start --global

# Enable request recording
inzibat start --record
```

### List routes

```bash
inzibat list
inzibat list --config my-service.json
```

Output:

```
METHOD     PATH                           TYPE
-------------------------------------------------------
GET        /api/hello                     MOCK
POST       /api/users                     PROXY
```

### Create a route interactively

```bash
inzibat create
```

Prompts for path, method, route type (Mock or Proxy), and type-specific fields, then appends the route to your config file.

## Configuration

Inzibat supports **JSON**, **YAML**, and **TOML** config files. The format is detected by file extension.

### Mock Route

Returns a static response without contacting any external service.

**JSON:**

```json
{
  "method": "GET",
  "path": "/api/users",
  "fakeResponse": {
    "statusCode": 200,
    "headers": { "Content-Type": "application/json" },
    "body": {
      "users": [
        { "id": 1, "name": "Alice" },
        { "id": 2, "name": "Bob" }
      ]
    }
  }
}
```

**YAML:**

```yaml
- method: GET
  path: /api/users
  fakeResponse:
    statusCode: 200
    headers:
      Content-Type: application/json
    body:
      users:
        - id: 1
          name: Alice
```

**TOML:**

```toml
[[routes]]
method = "GET"
path = "/api/users"

[routes.fakeResponse]
statusCode = 200

[routes.fakeResponse.headers]
Content-Type = "application/json"

[routes.fakeResponse.body]
# inline table for simple bodies
```

Use `bodyString` instead of `body` when the response is plain text:

```json
{
  "method": "GET",
  "path": "/healthz",
  "fakeResponse": {
    "statusCode": 200,
    "bodyString": "OK"
  }
}
```

### Proxy Route

Forwards requests to a real downstream service. Useful for partially mocking a system — mock the services you're building, proxy the ones you're not.

```json
{
  "method": "POST",
  "path": "/api/users",
  "requestTo": {
    "method": "POST",
    "host": "http://real-users-service:8081",
    "path": "/api/users",
    "headers": {
      "Authorization": "Bearer test-token"
    },
    "passWithRequestBody": true,
    "passWithRequestHeaders": true,
    "inErrorReturn500": true
  }
}
```

| Field | Description | Default |
|---|---|---|
| `method` | HTTP method for the upstream request | `GET` |
| `host` | Target host URL (must include `http://` or `https://`) | *required* |
| `path` | Target path on the upstream host | *required* |
| `headers` | Static headers to add to the upstream request | `{}` |
| `body` | Static body to send upstream | `null` |
| `passWithRequestBody` | Forward the original request body | `false` |
| `passWithRequestHeaders` | Forward the original request headers | `false` |
| `inErrorReturn500` | Return HTTP 500 when the upstream call fails | `false` |
| `circuitBreaker` | Per-route circuit breaker override | `null` |

### Circuit Breaker

Protect your mock server from hanging when proxied services are down. Configure globally or per-route.

```json
{
  "serverPort": 8080,
  "circuitBreaker": {
    "enabled": true,
    "failureThreshold": 5,
    "minimumRequests": 10,
    "openTimeoutMs": 30000,
    "halfOpenMaxRequests": 2,
    "successThreshold": 2
  },
  "routes": []
}
```

| Field | Description | Default |
|---|---|---|
| `enabled` | Enable the circuit breaker | `false` |
| `failureThreshold` | Consecutive failures before opening | `5` |
| `minimumRequests` | Minimum requests before evaluating | `10` |
| `openTimeoutMs` | Time (ms) to wait before half-open | `30000` |
| `halfOpenMaxRequests` | Max test requests in half-open state | `2` |
| `successThreshold` | Successes needed to close from half-open | `2` |

Per-route overrides merge with the global config — only the fields you set are overridden.

### Configuration Reference

**Top-level fields:**

| Field | Type | Description |
|---|---|---|
| `$schema` | `string` | JSON Schema path for editor validation |
| `serverPort` | `number` | Port to listen on |
| `routes` | `Route[]` | List of route definitions |
| `healthCheckRoute` | `boolean` | Enable `GET /health` endpoint |
| `circuitBreaker` | `CircuitBreakerConfig` | Global circuit breaker settings |

**Route:**

| Field | Type | Description |
|---|---|---|
| `method` | `string` | HTTP method (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`) |
| `path` | `string` | URL path to match |
| `fakeResponse` | `FakeResponse` | Static response (mock mode) |
| `requestTo` | `RequestTo` | Upstream forwarding config (proxy mode) |

**FakeResponse:**

| Field | Type | Description |
|---|---|---|
| `statusCode` | `number` | HTTP status code |
| `headers` | `object` | Response headers |
| `body` | `object` | JSON response body |
| `bodyString` | `string` | Plain-text response body |

## CLI Reference

```
inzibat [OPTIONS] [COMMAND]
```

**Global options:**

| Flag | Short | Description |
|---|---|---|
| `--config <PATH>` | `-c` | Path to config file |
| `--global` | `-g` | Use `~/.inzibat.config.json` |
| `--record` | `-r` | Enable request recording |

**Commands:**

| Command | Aliases | Description |
|---|---|---|
| `start` | `s`, `server`, `start-server` | Start the mock server (default) |
| `create` | `c` | Create a route interactively |
| `list` | `ls`, `l`, `list-routes` | List all configured routes |
| `record list` | `record ls` | List recorded requests |
| `record export` | `record e` | Export recorded session to file |
| `record clear` | `record clr` | Clear all recorded requests |

## Request Recording

Start the server with `--record` to capture all incoming requests:

```bash
inzibat start --record
```

### List recorded requests

```bash
inzibat record list
inzibat record list --addr localhost:9090
```

### Export a session

Export as raw JSON:

```bash
inzibat record export --output session.json
```

Export as an inzibat config file (converts recordings into reusable mock routes):

```bash
inzibat record export --format inzibat --output mocks.json
```

### Clear recordings

```bash
inzibat record clear
```

### Admin API

The recorder also exposes a REST API while the server is running:

| Endpoint | Method | Description |
|---|---|---|
| `/_inzibat/recorder/entries` | `GET` | List all recorded entries |
| `/_inzibat/recorder/session` | `GET` | Get the full recorded session |
| `/_inzibat/recorder/clear` | `POST` | Clear all recordings |

## Examples

Full example configs are available in the [`examples/`](examples/) directory:

| File | Description |
|---|---|
| [`quickstart.json`](examples/quickstart.json) | Minimal mock route |
| [`inzibat.json`](examples/inzibat.json) | Full JSON config with mock + proxy routes |
| [`inzibat.yaml`](examples/inzibat.yaml) | YAML config with circuit breaker |
| [`inzibat.toml`](examples/inzibat.toml) | TOML config |
| [`inzibat.schema.json`](examples/inzibat.schema.json) | JSON Schema for editor validation |

### Editor integration

Add the schema reference to the top of your JSON config for autocomplete and validation:

```json
{
  "$schema": "./examples/inzibat.schema.json",
  "serverPort": 8080,
  "routes": []
}
```

For YAML, add the schema comment as the first line:

```yaml
# yaml-language-server: $schema=./examples/inzibat.schema.json
serverPort: 8080
```

## Contributing

Contributions are welcome. To get started:

```bash
git clone https://github.com/lynicis/inzibat-rs.git
cd inzibat-rs
cargo build
cargo run -- start
```

## License

Licensed under the [MIT License](LICENSE).
