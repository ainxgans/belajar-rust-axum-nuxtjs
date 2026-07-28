# Real-time Order Matching Engine

Studi kasus Axum (Rust) + Nuxt 3: mini exchange dengan order book, matching engine, dan live WebSocket feed.

## Jalankan lokal

```bash
# Terminal 1: API
cd apps/api && cargo run

# Terminal 2: Web
cd apps/web && npm run dev

# Terminal 3: Simulator bot (opsional)
node bench/scripts/simulator.js 20 60   # 20 order/s selama 60 detik
```

- API: http://localhost:3001
- Web: http://localhost:3000

## Docker

```bash
docker-compose up --build
```

## Benchmark

Butuh [k6](https://k6.io/) terinstall.

```bash
# Load test HTTP
k6 run bench/scripts/load_test.js

# WebSocket concurrency test
k6 run bench/scripts/ws_test.js
```

## Endpoints

| Method | Path | Deskripsi |
|--------|------|-----------|
| POST | /orders | Submit limit order `{side, price, quantity}` |
| GET | /orderbook | Snapshot order book |
| WS | /ws | Subscribe live updates |

## Arsitektur

```
POST /orders
    └─► OrderBook::submit()  (RwLock, price-time priority BTreeMap)
         └─► trades + updated snapshot
              └─► broadcast::Sender → semua WebSocket subscribers
```

## Fase

- [x] Fase 1: Fondasi (structs, REST endpoints)
- [x] Fase 2: Matching engine + unit tests
- [x] Fase 3: WebSocket broadcast + Nuxt frontend + simulator
- [x] Fase 4: Benchmark scripts (k6)
- [x] Fase 5: Docker Compose
