<!-- Adds a status pulse beside text that describes the state. -->
<script setup lang="ts">
defineProps<{ tone?: "success" | "error"; once?: boolean }>();
</script>

<template>
  <span
    class="status-pulse"
    :class="{ 'status-pulse-error': tone === 'error', 'status-pulse-once': once }"
    aria-hidden="true"
  ></span>
</template>

<style scoped>
/* Reserve one line of height so the dot aligns with the start of wrapped text. */
.status-pulse {
  display: inline-grid;
  width: 1rem;
  height: 1lh;
  place-items: center;
  color: var(--status-success-indicator);
}

.status-pulse-error {
  color: var(--status-error-indicator);
}

.status-pulse::before,
.status-pulse::after {
  grid-area: 1 / 1;
  border-radius: 50%;
  background: currentColor;
  content: "";
}

.status-pulse::before {
  width: 0.375rem;
  height: 0.375rem;
}

/* The expanding pulse fades around a steady dot without moving the layout. */
.status-pulse::after {
  width: 1rem;
  height: 1rem;
  animation: status-pulse 1.6s ease-out infinite;
}

/* A one-time cue leaves only the steady dot after the ring fades. */
.status-pulse-once::after {
  animation-iteration-count: 1;
  animation-fill-mode: both;
}

@keyframes status-pulse {
  from {
    transform: scale(0.375);
    opacity: 0.55;
  }

  to {
    transform: scale(1);
    opacity: 0;
  }
}

@media (prefers-reduced-motion: reduce), (forced-colors: active) {
  .status-pulse::after {
    content: none;
  }
}

@media (forced-colors: active) {
  .status-pulse {
    color: CanvasText;
  }

  .status-pulse::before {
    forced-color-adjust: none;
  }
}
</style>
