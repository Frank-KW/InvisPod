<script lang="ts">
  import markUrl from "../../src-tauri/icons/icon-source/mark.png";

  export let large = false;
  export let inverted = false;
  export let decorative = false;
</script>

<span class:large class:inverted class="brand-mark" aria-hidden={decorative ? "true" : undefined}>
  <img src={markUrl} alt={decorative ? "" : "InvisPod"} />
</span>
