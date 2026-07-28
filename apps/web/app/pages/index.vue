<template>
  <div class="min-h-screen flex items-center justify-center bg-gray-950">
    <UCard class="w-full max-w-md">
      <template #header>
        <h1 class="text-xl font-bold text-center">Multichat</h1>
      </template>

      <div class="flex flex-col gap-4">
        <UFormGroup label="Username">
          <UInput
            v-model="form.username"
            placeholder="Masukkan username"
            :maxlength="32"
            autofocus
          />
        </UFormGroup>

        <UFormGroup label="Room ID">
          <UInput
            v-model="form.roomId"
            placeholder="Contoh: general, rust-chat"
            :maxlength="32"
            @keydown.enter="join"
          />
        </UFormGroup>

        <UButton block :disabled="!canJoin" @click="join">
          Join Room
        </UButton>

        <p v-if="error" class="text-red-500 text-sm text-center">{{ error }}</p>
      </div>
    </UCard>
  </div>
</template>

<script setup lang="ts">
const form = reactive({ username: '', roomId: '' })
const error = ref('')

const canJoin = computed(() =>
  form.username.trim().length > 0 && /^[a-zA-Z0-9-]+$/.test(form.roomId)
)

function join() {
  if (!canJoin.value) {
    error.value = 'Username wajib diisi. Room ID hanya boleh huruf, angka, dan dash.'
    return
  }
  navigateTo(`/room/${form.roomId}?username=${encodeURIComponent(form.username.trim())}`)
}
</script>
