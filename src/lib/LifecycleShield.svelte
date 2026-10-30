<script lang="ts">
  import BrandMark from "./BrandMark.svelte";
</script>

<div class="lock-screen security-curtain" aria-live="assertive">
  <div class="lock-card">
    <BrandMark large />
    <h1 class="lock-title">Securing InvisPod…</h1>
    <p class="lock-subtitle">The Mac session became inactive. InvisPod is saving pending changes and removing decrypted vault data from memory.</p>
  </div>
</div>
