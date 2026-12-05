<!-- Draws a consistent set of decorative line icons for the workspace. -->
<script setup lang="ts">
// Icons inherit the label and color of the control or surface around them.
defineProps<{
  name: "brand" | "home" | "document" | "search" | "arrow" | "sun" | "theme" | "sidebar" | "globe" | "trash" | "lock" | "reload"
    | "new-document" | "folder" | "chevron" | "list" | "grid" | "more" | "pin" | "visual-document" | "house"
    | "pointer" | "pan" | "note" | "text" | "mind-map" | "flowchart" | "connector"
    | "line" | "line-connector" | "elbow-connector" | "curve-connector"
    | "remove-window" | "add-window" | "restore-windows" | "clear-assignment";
}>();
</script>

<template>
  <!-- The neighboring text or control name supplies the accessible label. -->
  <svg
    aria-hidden="true"
    :class="{ 'workspace-direction-icon': ['arrow', 'chevron', 'line', 'line-connector', 'elbow-connector', 'curve-connector'].includes(name) }"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.65"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <path v-if="name === 'brand'" d="m3 7 9-4 9 4-9 4-9-4Zm0 5 9 4 9-4M3 17l9 4 9-4" />
    <path
      v-else-if="name === 'home'"
      d="M3.5 4h7v7h-7zM13.5 4h7v7h-7zM3.5 14h7v6.5h-7zM13.5 14h7v6.5h-7z"
    />
    <path v-else-if="name === 'document'" d="M6 3.5h8l4 4v13H6zM14 3.5v4h4M9 12h6m-6 4h6" />
    <!-- Use the same line weight for document types and library actions. -->
    <path v-else-if="name === 'new-document'" d="M13 21H5V3h9l5 5v4M14 3v5h5m-4 10h7m-3.5-3.5v7" />
    <path v-else-if="name === 'house'" d="m3 10 9-7 9 7M5 9v11h5v-6h4v6h5V9" />
    <path v-else-if="name === 'visual-document'" d="M6 3.5h8l4 4v13H6zM14 3.5v4h4M9 16l3-5 3 5z" />
    <path v-else-if="name === 'folder'" d="M3 19V6h6l2 2h10v11z" />
    <path v-else-if="name === 'chevron'" d="m6 9 6 6 6-6" />
    <path v-else-if="name === 'list'" d="M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01" />
    <path v-else-if="name === 'grid'" d="M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z" />
    <path v-else-if="name === 'more'" d="M5 12h.01M12 12h.01M19 12h.01" stroke-width="3" />
    <path v-else-if="name === 'pin'" d="m15 3 6 6-4 1-3 3v4l-2 2-7-7 2-2h4l3-3zM8 16l-5 5" />
    <!-- Match the focused canvas controls to the shared workspace icon style. -->
    <path v-else-if="name === 'pointer'" d="M5 3v15l4.5-4 3 6 2.5-1.3-3-6H18z" />
    <path v-else-if="name === 'pan'" d="M7 11V6a1.5 1.5 0 0 1 3 0v4-6a1.5 1.5 0 0 1 3 0v6-5a1.5 1.5 0 0 1 3 0v5-3a1.5 1.5 0 0 1 3 0v7a6 6 0 0 1-12 2l-3-4a1.5 1.5 0 0 1 2-2l1 1z" />
    <path v-else-if="name === 'note'" d="M4 4h16v10l-6 6H4zM14 20v-6h6M8 8h8m-8 4h3" />
    <path v-else-if="name === 'text'" d="M4 7V4h16v3M12 4v16m-4 0h8" />
    <path v-else-if="name === 'mind-map'" d="M3 10h5v5H3zM16 3h5v5h-5zm0 13h5v5h-5zM8 12h4m0-7v13m0-13h4m-4 13h4" />
    <path v-else-if="name === 'flowchart'" d="m12 3 6 5-6 5-6-5zM12 13v4m-7 0h14v4H5z" />
    <path v-else-if="name === 'connector'" d="M4 18h5v-6h9m-3-3 3 3-3 3M4 18h.01" />
    <path v-else-if="name === 'line'" d="M5 19 19 5" />
    <path v-else-if="name === 'line-connector'" d="M5 19 19 5m-7 0h7v7" />
    <path v-else-if="name === 'elbow-connector'" d="M4 19h6v-9h10m-4-4 4 4-4 4" />
    <path v-else-if="name === 'curve-connector'" d="M4 19v-2a7 7 0 0 1 7-7h9m-4-4 4 4-4 4" />
    <path
      v-else-if="name === 'search'"
      d="M20 20l-4.25-4.25M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0Z"
    />
    <path v-else-if="name === 'arrow'" d="M5 12h14m-6-6 6 6-6 6" />
    <path v-else-if="name === 'reload'" d="M20 6v5h-5m4.3-1.1a7.5 7.5 0 1 0 .1 4.8" />
    <path v-else-if="name === 'trash'" d="M4 7h16m-14 0 1 13h10l1-13M9 7V4h6v3m-5 3v7m4-7v7" />
    <!-- Use distinct outlines for selecting, adding, and releasing project windows. -->
    <path v-else-if="name === 'remove-window'" d="M12 19H4V5h16v6M4 9h16m-7 8h8" />
    <path v-else-if="name === 'add-window'" d="M12 19H4V5h16v6M4 9h16m-3 4v8m-4-4h8" />
    <path v-else-if="name === 'restore-windows'" d="M9 4H4v5m0-5 6 6m5 10h5v-5m0 5-6-6" />
    <path v-else-if="name === 'clear-assignment'" d="M12 19H4V5h16v6M4 9h16m-6 5 6 6m0-6-6 6" />
    <!-- Match the other workspace shortcuts with a line icon for Vault. -->
    <path v-else-if="name === 'lock'" d="M7 10V7a5 5 0 0 1 10 0v3M5 10h14v11H5zm7 5v2" />
    <!-- Use the shared outline style for the Crawler shortcut. -->
    <path
      v-else-if="name === 'globe'"
      d="M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0ZM3 12h18m-9-9a13 13 0 0 1 0 18 13 13 0 0 1 0-18Z"
    />
    <path
      v-else-if="name === 'sun'"
      d="M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"
    />
    <path v-else-if="name === 'sidebar'" d="M5 5h14a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1Zm5 0v14" />
    <path v-else d="M12 3a9 9 0 1 0 9 9 7 7 0 0 1-9-9Z" />
  </svg>
</template>
