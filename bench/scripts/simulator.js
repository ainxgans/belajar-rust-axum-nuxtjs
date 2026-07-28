#!/usr/bin/env node
// Bot simulator: kirim random limit orders ke API
// Usage: node simulator.js [rate_per_sec=10] [duration_sec=30]

const API = 'http://localhost:3001'
const ratePerSec = parseInt(process.argv[2] || '10')
const durationSec = parseInt(process.argv[3] || '30')

const intervalMs = 1000 / ratePerSec
const mid = 1000

let sent = 0
let errors = 0

async function sendOrder() {
  const side = Math.random() < 0.5 ? 'Buy' : 'Sell'
  const offset = Math.floor(Math.random() * 20) - 10
  const price = mid + offset
  const quantity = Math.floor(Math.random() * 10) + 1

  try {
    const res = await fetch(`${API}/orders`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ side, price, quantity }),
    })
    if (!res.ok) errors++
    else sent++
  } catch {
    errors++
  }
}

const interval = setInterval(sendOrder, intervalMs)

setTimeout(() => {
  clearInterval(interval)
  console.log(`Done: ${sent} orders sent, ${errors} errors, rate=${ratePerSec}/s, duration=${durationSec}s`)
  process.exit(0)
}, durationSec * 1000)

console.log(`Simulator running: ${ratePerSec} orders/sec for ${durationSec}s`)
