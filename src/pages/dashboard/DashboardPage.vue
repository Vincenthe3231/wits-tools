<!-- Presents the searchable live tool catalog in a left-aligned dashboard. -->
<script setup lang="ts">
import { computed } from "vue";

import BlurCard from "../../components/ui/BlurCard.vue";
import WorkspaceIcon from "../../components/ui/WorkspaceIcon.vue";
import { searchTools } from "../../utils/dashboard/tool-search";

// The toolbar supplies the catalog filter, leaving the tool links available.
const props = defineProps<{ query: string }>();
const matches = computed(() => searchTools(props.query));

function navigateResults(event: KeyboardEvent) {
  if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
  const list = event.currentTarget as HTMLElement;
  const links = Array.from(list.querySelectorAll<HTMLAnchorElement>("[data-tool-result]"));
  const current = links.findIndex((link) => link === document.activeElement);
  if (current < 0) return;
  const offset = event.key === "ArrowDown" ? 1 : -1;
  event.preventDefault();
  links[(current + offset + links.length) % links.length]?.focus();
}
</script>

<template>
  <main class="tools-dashboard">
    <!-- The broad opening band introduces the workspace and its primary action. -->
    <BlurCard as="section" class="dashboard-intro" aria-labelledby="dashboard-title">
      <div>
        <h1 id="dashboard-title">Your toolkit</h1>
        <p>Edit Markdown, test an API, or crawl a website.</p>
        <RouterLink class="dashboard-primary" :to="{ name: 'editor' }">
          Open Editor
          <WorkspaceIcon name="arrow" />
        </RouterLink>
      </div>
      <span class="dashboard-emblem" aria-hidden="true"><WorkspaceIcon name="brand" /></span>
    </BlurCard>

    <!-- The shorter second band leads into a left-aligned list of live tools. -->
    <section class="dashboard-catalog" aria-labelledby="catalog-title">
      <h2 id="catalog-title">All tools</h2>
      <ul v-if="matches.length" class="dashboard-tool-list" @keydown="navigateResults">
        <li v-for="tool in matches" :key="tool.routeName">
          <BlurCard class="dashboard-tool" data-tool-result :to="{ name: tool.routeName }">
            <span class="dashboard-tool-icon"><WorkspaceIcon :name="tool.icon" /></span>
            <span>
              <strong>{{ tool.name }}</strong>
              <span class="dashboard-tool-description">{{ tool.description }}</span>
            </span>
            <WorkspaceIcon class="dashboard-tool-arrow" name="arrow" />
          </BlurCard>
        </li>
      </ul>
      <p v-else class="workspace-no-results" role="status">No tools match your search.</p>
    </section>
  </main>
</template>
