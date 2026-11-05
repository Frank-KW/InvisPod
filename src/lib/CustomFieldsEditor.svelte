<script lang="ts">
  import { tick } from "svelte";
  import {
    createCustomField,
    MAX_CUSTOM_FIELD_LABEL_LENGTH,
    MAX_CUSTOM_FIELD_VALUE_LENGTH,
    type CustomField
  } from "./customFields";

  export let fields: CustomField[] = [];

  let rows: HTMLElement | null = null;

  const addField = async (label: string) => {
    fields = [...fields, createCustomField(label)];
    await tick();
    // A preset already names the field, so the next thing to type is its value.
    const inputs = rows?.querySelectorAll<HTMLInputElement>(label ? ".custom-field-value-input" : ".custom-field-label-input");
    inputs?.[inputs.length - 1]?.focus();
  };

  const removeField = (fieldId: string) => {
    fields = fields.filter((field) => field.id !== fieldId);
  };
</script>

<div class="custom-fields-editor" role="group" aria-label="Additional fields">
  <span class="custom-fields-title">Additional fields</span>

  {#if fields.length > 0}
    <div class="custom-field-rows" bind:this={rows}>
      {#each fields as field, index (field.id)}
        <div class="custom-field-row">
          <input
            class="input custom-field-label-input"
            aria-label={`Field ${index + 1} name`}
            autocomplete="off"
            maxlength={MAX_CUSTOM_FIELD_LABEL_LENGTH}
            placeholder="Name"
            bind:value={field.label}
          />
          <input
            class="input custom-field-value-input"
            aria-label={`Field ${index + 1} value`}
            autocomplete="off"
            maxlength={MAX_CUSTOM_FIELD_VALUE_LENGTH}
            placeholder="Value"
            bind:value={field.value}
          />
          <button
            class="danger-button small"
            type="button"
            aria-label={`Delete field ${index + 1}`}
            on:click={() => removeField(field.id)}
          >Delete</button>
        </div>
      {/each}
    </div>
  {/if}

  <div class="button-row compact">
    <button class="secondary-button small" type="button" on:click={() => addField("Phone")}>Add phone</button>
    <button class="secondary-button small" type="button" on:click={() => addField("Email")}>Add email</button>
    <button class="secondary-button small" type="button" on:click={() => addField("")}>Add other</button>
  </div>
</div>
