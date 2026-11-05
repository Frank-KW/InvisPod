<script lang="ts">
  import type { CustomField } from "./customFields";

  export let fields: CustomField[] = [];
  export let onCopy: (value: string) => void;
</script>

<dl class="custom-fields-list">
  {#each fields as field (field.id)}
    <div class="custom-fields-list-row">
      <dt>{field.label}</dt>
      <dd class="custom-field-value">{field.value}</dd>
      <button class="secondary-button small" type="button" aria-label={`Copy ${field.label}`} on:click={() => onCopy(field.value)}>Copy</button>
    </div>
  {/each}
</dl>
