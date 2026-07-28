export interface ChatMessage {
  type: 'message' | 'join' | 'leave'
  username: string
  text?: string
  timestamp?: string
  system?: boolean
}

export function useChat(roomId: string, username: string) {
  const WS_URL = `ws://localhost:3001/ws/${roomId}?username=${encodeURIComponent(username)}`

  const messages = ref<ChatMessage[]>([])
  const members = ref<string[]>([])
  const connected = ref(false)

  let ws: WebSocket | null = null
  let retryDelay = 1000

  function connect() {
    ws = new WebSocket(WS_URL)

    ws.onopen = () => {
      connected.value = true
      retryDelay = 1000
    }

    ws.onclose = () => {
      connected.value = false
      setTimeout(() => {
        retryDelay = Math.min(retryDelay * 2, 16000)
        connect()
      }, retryDelay)
    }

    ws.onmessage = (e) => {
      const event = JSON.parse(e.data)

      if (event.type === 'history') {
        const hist: ChatMessage[] = (event.messages ?? []).map((m: any) => ({
          type: 'message',
          username: m.username,
          text: m.text,
          timestamp: m.timestamp,
        }))
        messages.value = [...hist, ...messages.value]
        return
      }

      if (event.type === 'join') {
        if (!members.value.includes(event.username)) {
          members.value.push(event.username)
        }
        messages.value.push({ type: 'join', username: event.username, system: true })
      }

      if (event.type === 'leave') {
        members.value = members.value.filter((m: string) => m !== event.username)
        messages.value.push({ type: 'leave', username: event.username, system: true })
      }

      if (event.type === 'message') {
        messages.value.push({
          type: 'message',
          username: event.username,
          text: event.text,
          timestamp: event.timestamp,
        })
      }
    }
  }

  function sendMessage(text: string) {
    if (ws?.readyState === WebSocket.OPEN) {
      ws.send(text)
    }
  }

  function disconnect() {
    ws?.close()
  }

  onMounted(connect)
  onUnmounted(disconnect)

  return { messages, members, connected, sendMessage, disconnect }
}
