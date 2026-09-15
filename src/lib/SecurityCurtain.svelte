<script lang="ts">
  export let message = "";
  export let saveError = "";
  export let busy = false;
  export let onRetry: () => void | Promise<void> = () => undefined;
  export let onDiscard: () => void | Promise<void> = () => undefined;
</script>

<div class="lock-screen security-curtain">
  <div class="lock-card">
    <div class="brand-mark big">KV</div>
    <h1 class="lock-title">InvisPod needs your attention</h1>
    <p class="lock-subtitle">
      {message} InvisPod did not discard your latest changes because the save or lock operation failed.
    </p>
    <p class="lock-error">{saveError}</p>
    <div class="button-row">
      <button class="primary-button" type="button" on:click={onRetry} disabled={busy}>
        {busy ? "Retrying…" : "Retry save and lock"}
      </button>
      <button class="danger-button" type="button" on:click={onDiscard} disabled={busy}>
        Lock and discard changes
      </button>
    </div>
  </div>
</div>
