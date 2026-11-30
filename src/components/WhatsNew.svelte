<script lang="ts">
  import Modal from "./Modal.svelte";
  import { app, errorToast } from "../lib/app.svelte";
  import { api } from "../lib/api";
  import { noteBlocks, noteParts } from "../lib/notes";

  const close = () => (app.whatsNew = null);
  const open = (version: string | null) => api.openReleasePage(version).catch(errorToast);
</script>

{#snippet line(text: string)}
  {#each noteParts(text) as part, k (k)}{#if part.url}<button class="link" title={part.url} onclick={() => api.openNoteLink(part.url!).catch(errorToast)}>🔗 {part.text}</button>{:else}{part.text}{/if}{/each}
{/snippet}

{#if app.whatsNew}
  {@const w = app.whatsNew}
  <Modal title="What's new in {w.version} ✨" onclose={close}>
    {#if w.notes === undefined}
      <p class="muted">Getting the notes…</p>
    {:else if w.notes}
      <div class="notes">
        {#each noteBlocks(w.notes) as b, i (i)}
          {#if b.kind === "list"}
            <ul>{#each b.items as item, j (j)}<li>{@render line(item)}</li>{/each}</ul>
          {:else if b.kind === "title"}
            <p><strong>{@render line(b.text)}</strong></p>
          {:else}
            <p>{@render line(b.text)}</p>
          {/if}
        {/each}
      </div>
    {:else}
      <p class="muted">{w.failed ? "Couldn't load the notes right now." : "No notes for this version."} You can read them on GitHub.</p>
    {/if}
    <p class="star small muted">
      Enjoying the app? <button class="link" onclick={() => api.openRepoPage().catch(errorToast)}>⭐ Star it on GitHub</button> so I know! 💕
    </p>
    <div class="row foot">
      <button class="soft small" onclick={() => open(w.version)}>See it on GitHub</button>
      <button class="soft small" onclick={() => open(null)}>All updates</button>
      <span class="grow"></span>
      <button onclick={close}>Nice!</button>
    </div>
  </Modal>
{/if}

<style>
  .notes { max-height: 55vh; overflow: auto; }
  .notes p { margin: 0 0 8px; }
  .notes ul { margin: 0 0 8px; padding-left: 20px; display: grid; gap: 6px; }
  .star { margin: 12px 0 0; padding-top: 10px; border-top: 1px solid color-mix(in srgb, currentColor 12%, transparent); }
  .link { background: none; border: none; padding: 0; color: var(--accent); font: inherit; font-weight: 600; cursor: pointer; }
  .link:hover { text-decoration: underline; }
  .foot { margin-top: 14px; flex-wrap: wrap; gap: 8px; }
  .grow { flex: 1; }
</style>
