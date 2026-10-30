<script lang="ts">
  import BrandMark from "./BrandMark.svelte";

  type BackupPreview = { groupCount: number; itemCount: number };
  type BackupKind = "encrypted" | "legacy-plaintext";

  export let loading = false;
  export let createMode = false;
  export let lockPassword = "";
  export let lockConfirmPassword = "";
  export let lockBusy = false;
  export let lockError = "";
  export let restoreFileName = "";
  export let restoreKind: BackupKind = "encrypted";
  export let restorePassword = "";
  export let restoreConfirmPassword = "";
  export let restoreError = "";
  export let restoreBusy = false;
  export let restorePreview: BackupPreview | null = null;
  export let strengthFromPassword: (value: string) => number = () => 0;
  export let statusFromStrength: (strength: number) => string = () => "alert";
  export let strengthLabel: (strength: number) => string = () => "Very weak";
  export let onUnlock: () => void | Promise<void> = () => undefined;
  export let onCancelOperation: () => void | Promise<void> = () => undefined;
  export let onSelectRestore: (event: Event) => void | Promise<void> = () => undefined;
  export let onReviewRestore: () => void | Promise<void> = () => undefined;
  export let onConfirmRestore: () => void | Promise<void> = () => undefined;
  export let onCancelRestore: () => void = () => undefined;
  export let externalLinkError = "";
  export let onOpenPrivacy: () => void | Promise<void> = () => undefined;
  export let onOpenSupport: () => void | Promise<void> = () => undefined;
</script>

<div class="lock-screen">
  <div class="lock-card">
    <div class="lock-brand">
      <BrandMark large />
      <span>Local. Private. Yours.</span>
    </div>
    <h1 class="lock-title">InvisPod</h1>
    {#if loading}
      <p class="lock-subtitle">Loading vault…</p>
    {:else}
      <p class="lock-subtitle">
        {#if createMode}
          Create a master password to protect this vault. It is the only key that can decrypt your passwords — InvisPod cannot recover it for you.
        {:else}
          Enter your master password to unlock.
        {/if}
      </p>

      <form class="lock-form" on:submit|preventDefault={onUnlock}>
        <label class="field-stack">
          <span>Master password</span>
          <!-- svelte-ignore a11y-autofocus -->
          <input
            class="input"
            type="password"
            autocomplete={createMode ? "new-password" : "current-password"}
            bind:value={lockPassword}
            disabled={lockBusy}
            autofocus
          />
        </label>

        {#if createMode}
          <label class="field-stack">
            <span>Confirm password</span>
            <input
              class="input"
              type="password"
              autocomplete="new-password"
              bind:value={lockConfirmPassword}
              disabled={lockBusy}
            />
          </label>
          {#if lockPassword}
            <div class="feedback-card">
              <span class={`strength-pill ${statusFromStrength(strengthFromPassword(lockPassword))}`}>
                {strengthLabel(strengthFromPassword(lockPassword))}
              </span>
              <span>{strengthFromPassword(lockPassword)}% strength for your master password.</span>
            </div>
          {/if}
        {/if}

        {#if lockError}
          <p class="lock-error">{lockError}</p>
        {/if}

        <div class="button-row">
          <button class="primary-button" type="submit" disabled={lockBusy}>
            {#if lockBusy}
              {createMode ? "Creating vault…" : "Unlocking…"}
            {:else}
              {createMode ? "Create vault" : "Unlock"}
            {/if}
          </button>
          {#if lockBusy}
            <button class="secondary-button" type="button" on:click={onCancelOperation}>Cancel</button>
          {/if}
        </div>
      </form>

      <details class="lock-restore">
        <summary>Restore a backup (.kpbak or legacy .json)</summary>
        <div class="lock-restore-body">
          <p class="lock-restore-hint">
            {createMode
              ? "Restore your existing vault instead of creating an empty one."
              : "InvisPod validates the backup before replacing the current vault and keeps a recoverable previous copy."}
          </p>
          <label class="field-stack">
            <span>Backup file</span>
            <input class="input" type="file" accept=".kpbak,.json,application/json,application/octet-stream" on:change={onSelectRestore} />
          </label>
          {#if restoreFileName}
            <p class="feedback-line">Selected: {restoreFileName}</p>
            {#if restoreKind === "legacy-plaintext"}
              <div class="restore-warning">
                <strong>Unencrypted legacy backup detected</strong>
                <span>InvisPod will validate version 1 and encrypt it immediately with the new master password below.</span>
              </div>
              <label class="field-stack">
                <span>New master password</span>
                <input
                  class="input"
                  type="password"
                  autocomplete="new-password"
                  bind:value={restorePassword}
                  disabled={restoreBusy}
                />
              </label>
              <label class="field-stack">
                <span>Confirm new master password</span>
                <input
                  class="input"
                  type="password"
                  autocomplete="new-password"
                  bind:value={restoreConfirmPassword}
                  disabled={restoreBusy}
                />
              </label>
              {#if restorePassword}
                <div class="feedback-card">
                  <span class={`strength-pill ${statusFromStrength(strengthFromPassword(restorePassword))}`}>
                    {strengthLabel(strengthFromPassword(restorePassword))}
                  </span>
                  <span>{strengthFromPassword(restorePassword)}% strength for your new master password.</span>
                </div>
              {/if}
            {:else}
              <label class="field-stack">
                <span>Master password for this encrypted backup</span>
                <input
                  class="input"
                  type="password"
                  autocomplete="current-password"
                  bind:value={restorePassword}
                  disabled={restoreBusy}
                />
              </label>
            {/if}
            {#if restoreError}
              <p class="lock-error">{restoreError}</p>
            {/if}
            {#if restorePreview}
              <div class="restore-preview">
                <strong>{restoreKind === "legacy-plaintext" ? "Legacy backup ready to encrypt" : "Backup ready to restore"}</strong>
                <span>{restorePreview.itemCount} passwords · {restorePreview.groupCount} groups</span>
                <span>The current vault will remain available as <code>vault.previous.json</code>.</span>
                {#if restoreKind === "legacy-plaintext"}
                  <span>After verifying the import, remove the original plaintext file from unencrypted storage.</span>
                {/if}
              </div>
              <div class="button-row">
                <button
                  class="primary-button"
                  type="button"
                  on:click={onConfirmRestore}
                  disabled={restoreBusy ||
                    !restorePassword ||
                    (restoreKind === "legacy-plaintext" &&
                      (restorePassword.length < 8 || restorePassword !== restoreConfirmPassword))}
                >
                  {restoreBusy ? "Restoring…" : restoreKind === "legacy-plaintext" ? "Encrypt and import" : "Restore vault"}
                </button>
                {#if restoreBusy}
                  <button class="secondary-button" type="button" on:click={onCancelOperation}>Cancel operation</button>
                {:else}
                  <button class="secondary-button" type="button" on:click={onCancelRestore}>Cancel</button>
                {/if}
              </div>
            {:else}
              <div class="button-row">
                <button
                  class="primary-button"
                  type="button"
                  on:click={onReviewRestore}
                  disabled={restoreBusy || (restoreKind === "encrypted" && !restorePassword)}
                >
                  {restoreBusy ? "Checking backup…" : "Review backup"}
                </button>
                {#if restoreBusy}
                  <button class="secondary-button" type="button" on:click={onCancelOperation}>Cancel operation</button>
                {:else}
                  <button class="secondary-button" type="button" on:click={onCancelRestore}>Cancel</button>
                {/if}
              </div>
            {/if}
          {/if}
        </div>
      </details>
    {/if}

    <div class="lock-legal" aria-label="Privacy and support">
      <button type="button" on:click={onOpenPrivacy}>Privacy</button>
      <span aria-hidden="true"></span>
      <button type="button" on:click={onOpenSupport}>Support</button>
      <span aria-hidden="true"></span>
      <span>No account · No cloud</span>
    </div>
    {#if externalLinkError}
      <p class="lock-link-error" role="alert">{externalLinkError}</p>
    {/if}
  </div>
</div>
