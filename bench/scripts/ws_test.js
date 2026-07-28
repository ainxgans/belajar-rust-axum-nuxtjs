import http from 'k6/http'
import { check } from 'k6'
import ws from 'k6/ws'

// Test concurrent WebSocket connections
// k6 run bench/scripts/ws_test.js

export const options = {
  stages: [
    { duration: '10s', target: 100 },
    { duration: '30s', target: 1000 },
    { duration: '10s', target: 0 },
  ],
}

const WS_URL = 'ws://localhost:3001/ws'

export default function () {
  const res = ws.connect(WS_URL, {}, (socket) => {
    socket.on('message', (_data) => {})
    socket.on('error', () => socket.close())
    socket.setTimeout(() => socket.close(), 30000)
  })

  check(res, { 'connected': (r) => r && r.status === 101 })
}
