# Rencana Studi Kasus: Real-time Order Matching Engine

Belajar Axum (backend) + Nuxt.js (frontend) lewat studi kasus mini exchange
(order book + matching engine + live price feed), bukan CRUD biasa, supaya
bisa dibenchmark real (throughput, latency, concurrency) vs stack lain.

## Kenapa studi kasus ini

- CPU-bound (matching order) + I/O concurrency tinggi (ribuan koneksi WebSocket) —
  dua beban kerja yang paling kelihatan bedanya antara Rust dan Node/Python.
- Ada state yang harus konsisten (order book) — bagus buat belajar shared state
  di Axum (`Arc<Mutex<...>>` / `RwLock`, atau actor pattern).
- Hasilnya bisa divisualisasikan real-time di Nuxt (chart harga, order book depth).

## Struktur Monorepo

```
repo/
├── apps/
│   ├── api/              # Axum backend
│   │   ├── src/
│   │   │   ├── main.rs
│   │   │   ├── orderbook/    # matching engine
│   │   │   ├── ws/           # websocket broadcast
│   │   │   └── routes/
│   │   └── Cargo.toml
│   └── web/              # Nuxt frontend
│       ├── pages/
│       ├── components/
│       └── nuxt.config.ts
├── packages/
│   └── shared-types/     # TS types digenerate dari Rust struct (ts-rs)
├── bench/                # skrip load test (k6/wrk) + hasil
│   ├── scripts/
│   └── results/
├── docker-compose.yml    # api + web + (opsional) node-comparison service
└── README.md
```

## Fase Pengerjaan

### Fase 1 — Fondasi
- [ ] Setup workspace: `apps/api` (Axum + Tokio), `apps/web` (Nuxt 3)
- [ ] Struct dasar: `Order`, `Trade`, `OrderBook` (price-time priority, pakai `BTreeMap`)
- [ ] Endpoint REST: `POST /orders` (submit order), `GET /orderbook` (snapshot)

### Fase 2 — Matching Engine
- [ ] Algoritma matching (limit order, price-time priority)
- [ ] Unit test: skenario match penuh, partial match, no match
- [ ] Simpan trade history in-memory (boleh tambah Postgres/SQLite belakangan)

### Fase 3 — Real-time Layer
- [ ] WebSocket endpoint `/ws` broadcast: order book update + trade event
- [ ] Nuxt: subscribe WS, render order book depth + live trade tape
- [ ] Simulator: bot generator yang ngirim order random buat rame-ramein market

### Fase 4 — Benchmark
- [ ] Skrip `k6`/`wrk` untuk:
  - throughput submit order (req/s, p50/p95/p99 latency)
  - jumlah koneksi WebSocket concurrent yang stabil (1k, 5k, 10k+)
  - memory & CPU usage saat load (pakai `docker stats` atau `htop`)
- [ ] (Opsional) buat versi pembanding pakai Node.js/Express + ws, jalankan
      skrip yang sama, bandingkan hasilnya di `bench/results/`

### Fase 5 — Polish
- [ ] Dashboard Nuxt: order book depth chart, trade tape, latency stats real-time
- [ ] Dockerize semua service, `docker-compose up` buat jalanin full stack

## Tech Stack

| Layer      | Pilihan                                   |
|------------|--------------------------------------------|
| Backend    | Axum, Tokio, Serde                         |
| Realtime   | `tokio::sync::broadcast` + Axum WebSocket   |
| Frontend   | Nuxt 3, Pinia, Chart.js/ECharts            |
| Shared type| `ts-rs` (generate TS dari Rust struct)      |
| Benchmark  | k6 atau wrk                                |
| Infra      | Docker Compose                             |

## Metrik yang Diukur di Benchmark

- Requests/detik saat submit order (load test bertahap: 100 → 1k → 10k RPS)
- Latency p50/p95/p99 per request
- Jumlah koneksi WebSocket concurrent maksimum sebelum degradasi
- Memory footprint di beban puncak
