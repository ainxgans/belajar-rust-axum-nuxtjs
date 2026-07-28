import http from 'k6/http'
import { check, sleep } from 'k6'

// k6 run bench/scripts/load_test.js
// k6 run --vus 100 --duration 30s bench/scripts/load_test.js

export const options = {
  stages: [
    { duration: '10s', target: 50 },
    { duration: '30s', target: 200 },
    { duration: '10s', target: 0 },
  ],
  thresholds: {
    http_req_duration: ['p(95)<500'],
    http_req_failed: ['rate<0.01'],
  },
}

const API = 'http://localhost:3001'

export default function () {
  const side = Math.random() < 0.5 ? 'Buy' : 'Sell'
  const price = 1000 + Math.floor(Math.random() * 20) - 10
  const quantity = Math.floor(Math.random() * 10) + 1

  const res = http.post(
    `${API}/orders`,
    JSON.stringify({ side, price, quantity }),
    { headers: { 'Content-Type': 'application/json' } }
  )

  check(res, {
    'status 200': (r) => r.status === 200,
  })

  sleep(0.01)
}
