<script lang="ts">
  let { size = 26 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden="true">
  <path d="M7 8h18M10 16h12M13 24h6" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" />
  <circle cx="25" cy="24" r="2" fill="currentColor" opacity=".35" />
</svg>
