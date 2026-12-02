<!-- Labels the search field for the Recent documents list. -->
<script setup lang="ts">
import WorkspaceIcon from "../ui/WorkspaceIcon.vue";

const query = defineModel<string>({ required: true });
</script>

<template>
  <label class="editor-library-search">
    <WorkspaceIcon name="search" />
    <span class="sr-only">Search recent documents</span>
    <input v-model="query" type="search" placeholder="Search recent documents…" />
  </label>
</template>
