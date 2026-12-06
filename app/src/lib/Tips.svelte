<script lang="ts">
  import type { Tip } from "./api";
  import Icon from "./Icon.svelte";

  let { tips }: { tips: Tip[] } = $props();
  const icon = { warn: "alert", info: "sparkles", ok: "check" } as const;
</script>

<ul class="tips">
  {#each tips as t (t.title)}
    <li class={t.level}>
      <span class="ico"><Icon name={icon[t.level]} size={15} /></span>
      <div>
        <b>{t.title}</b>
        <p>{t.body}</p>
      </div>
    </li>
  {/each}
</ul>

<style>
  .tips {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  li {
    display: grid;
    grid-template-columns: 28px 1fr;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--surface);
  }
  .ico {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    color: var(--text-2);
    background: var(--surface-2);
  }
  li.warn {
    border-color: color-mix(in srgb, var(--warn) 40%, transparent);
  }
  li.warn .ico {
    color: var(--warn);
    background: color-mix(in srgb, var(--warn) 12%, transparent);
  }
  li.ok .ico {
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 12%, transparent);
  }
  b {
    font-weight: 600;
    font-size: 13px;
  }
  p {
    margin-top: 2px;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-2);
  }
</style>
