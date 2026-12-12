<script lang="ts">
  import { base } from '$app/paths';
  let { size = 22 }: { size?: number } = $props();
</script>

<img src={`${base}/logo.png`} width={size} height={size} alt="" draggable="false" />

<style>
  img {
    display: block;
    flex-shrink: 0;
    filter: drop-shadow(0 2px 8px rgba(80, 120, 255, 0.35));
  }
</style>
