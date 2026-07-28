<template>
  <div class="h-screen flex flex-col bg-gray-950 text-white">
    <div class="flex items-center gap-3 px-4 py-3 border-b border-gray-800 bg-gray-900">
      <UButton icon="i-heroicons-arrow-left" variant="ghost" size="sm" @click="navigateTo('/')" />
      <div class="flex-1">
        <h1 class="font-bold"># {{ roomId }}</h1>
        <p class="text-xs text-gray-400">{{ members.length }} online</p>
      </div>
      <UBadge :color="connected ? 'primary' : 'gray'" variant="solid">
        {{ connected ? 'Connected' : 'Reconnecting...' }}
      </UBadge>
    </div>

    <div class="flex flex-1 overflow-hidden">
      <div ref="messagesEl" class="flex-1 overflow-y-auto p-4 flex flex-col gap-2">
        <div v-if="messages.length === 0" class="text-gray-500 text-sm text-center mt-8">
          Belum ada pesan. Mulai percakapan!
        </div>

        <template v-for="(msg, i) in messages" :key="i">
          <div v-if="msg.system" class="text-xs text-gray-500 text-center py-1">
            <span v-if="msg.type === 'join'">{{ msg.username }} bergabung</span>
            <span v-else>{{ msg.username }} keluar</span>
          </div>

          <div v-else :class="['flex gap-2', msg.username === username ? 'flex-row-reverse' : '']">
            <div class="shrink-0 w-8 h-8 rounded-full bg-primary-600 flex items-center justify-center text-xs font-bold uppercase">
              {{ msg.username[0] }}
            </div>
            <div :class="['flex flex-col gap-1 max-w-xs lg:max-w-md', msg.username === username ? 'items-end' : 'items-start']">
              <span class="text-xs text-gray-400">{{ msg.username }}</span>
              <div :class="[
                'px-3 py-2 rounded-2xl text-sm',
                msg.username === username
                  ? 'bg-primary-600 text-white rounded-tr-sm'
                  : 'bg-gray-800 text-gray-100 rounded-tl-sm'
              ]">
                {{ msg.text }}
              </div>
              <span class="text-xs text-gray-600">
                {{ msg.timestamp ? new Date(msg.timestamp).toLocaleTimeString() : '' }}
              </span>
            </div>
          </div>
        </template>
      </div>

      <div class="w-48 border-l border-gray-800 bg-gray-900 p-3 hidden md:block">
        <p class="text-xs font-semibold text-gray-400 uppercase mb-2">Online — {{ members.length }}</p>
        <div v-for="m in members" :key="m" class="flex items-center gap-2 py-1">
          <span class="w-2 h-2 rounded-full bg-green-400 shrink-0"></span>
          <span class="text-sm truncate" :class="m === username ? 'text-primary-400 font-medium' : 'text-gray-300'">
            {{ m }}{{ m === username ? ' (you)' : '' }}
          </span>
        </div>
      </div>
    </div>

    <div class="px-4 py-3 border-t border-gray-800 bg-gray-900">
      <div class="flex gap-2">
        <UInput
          v-model="input"
          class="flex-1"
          :placeholder="`Pesan di #${roomId}...`"
          @keydown.enter="send"
        />
        <UButton :disabled="!input.trim()" @click="send">Kirim</UButton>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
const route = useRoute()
const roomId = route.params.id as string
const username = (route.query.username as string) || ''

if (!roomId || !username) {
  navigateTo('/')
}

const { messages, members, connected, sendMessage } = useChat(roomId, username)

const input = ref('')
const messagesEl = ref<HTMLElement | null>(null)

function send() {
  const text = input.value.trim()
  if (!text) return
  sendMessage(text)
  input.value = ''
}

watch(messages, async () => {
  await nextTick()
  if (messagesEl.value) {
    messagesEl.value.scrollTop = messagesEl.value.scrollHeight
  }
}, { deep: true })
</script>
