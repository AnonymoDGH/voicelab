<script lang="ts">
  import ModView from "./ModView.svelte";
  import type { Widget } from "./widgets";

  // Draws what a mod described. Everything here is VoiceLab's own markup: a mod only chooses
  // which widgets, their text and their values.
  let { tree, fire }: { tree: Widget; fire: (fn: number | null, value?: unknown) => void } = $props();

  let timer: ReturnType<typeof setTimeout> | undefined;
  /** Sliders send while you drag, but not more than ~12 times a second. */
  function drag(fn: number | null, value: number) {
    if (timer) return;
    timer = setTimeout(() => (timer = undefined), 80);
    fire(fn, value);
  }
</script>

{#if tree.type === "text"}
  <p class="text {tree.tone ?? ''}">{tree.text}</p>
{:else if tree.type === "heading"}
  <h3>{tree.text}</h3>
{:else if tree.type === "button"}
  <button class:signal={tree.primary} onclick={() => fire(tree.fn)}>{tree.label}</button>
{:else if tree.type === "toggle"}
  <label class="toggle">
    <input type="checkbox" checked={tree.value} onchange={(e) => fire(tree.fn, e.currentTarget.checked)} />
    <span>{tree.label}</span>
  </label>
{:else if tree.type === "slider"}
  <label class="slider">
    <span class="top"><span>{tree.label}</span><span class="mono val">{tree.value}{tree.unit}</span></span>
    <input
      type="range"
      min={tree.min}
      max={tree.max}
      step={tree.step}
      value={tree.value}
      oninput={(e) => drag(tree.fn, +e.currentTarget.value)}
      onchange={(e) => fire(tree.fn, +e.currentTarget.value)}
    />
  </label>
{:else if tree.type === "select"}
  <label class="field">
    <span>{tree.label}</span>
    <select value={tree.value} onchange={(e) => fire(tree.fn, e.currentTarget.value)}>
      {#each tree.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
    </select>
  </label>
{:else if tree.type === "input"}
  <label class="field">
    <span>{tree.label}</span>
    <input
      value={tree.value}
      placeholder={tree.placeholder}
      onchange={(e) => fire(tree.fn, e.currentTarget.value)}
      onkeydown={(e) => e.key === "Enter" && fire(tree.fn, e.currentTarget.value)}
    />
  </label>
{:else if tree.type === "meter"}
  <div class="meter">
    {#if tree.label}<span class="label">{tree.label}</span>{/if}
    <div class="bar" role="meter" aria-label={tree.label} aria-valuemin={0} aria-valuemax={1} aria-valuenow={tree.value}>
      <div class="fill {tree.tone ?? ''}" style="width:{Math.round(tree.value * 100)}%"></div>
    </div>
  </div>
{:else if tree.type === "row"}
  <div class="row">{#each tree.children as c, i (i)}<ModView tree={c} {fire} />{/each}</div>
{:else if tree.type === "column"}
  <div class="column">{#each tree.children as c, i (i)}<ModView tree={c} {fire} />{/each}</div>
{:else if tree.type === "card"}
  <section class="card">
    {#if tree.title}<span class="label">{tree.title}</span>{/if}
    {#each tree.children as c, i (i)}<ModView tree={c} {fire} />{/each}
  </section>
{:else if tree.type === "divider"}
  <hr />
{/if}

<style>
  .text {
    font-size: 13px;
    color: var(--text);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .text.muted {
    color: var(--text-2);
  }
  .text.ok {
    color: var(--ok);
  }
  .text.warn {
    color: var(--warn);
  }
  .text.bad {
    color: var(--bad);
  }
  .text.mono {
    font-family: var(--mono);
    font-size: 12.5px;
  }
  h3 {
    font-size: 15px;
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    cursor: pointer;
  }
  .field,
  .slider {
    display: grid;
    gap: 5px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .top {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .val {
    color: var(--text);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .column {
    display: grid;
    gap: 8px;
  }
  .card {
    display: grid;
    gap: 9px;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: var(--r);
    background: var(--surface-2);
  }
  .meter {
    display: grid;
    gap: 4px;
    min-width: 120px;
    flex: 1;
  }
  .bar {
    height: 8px;
    border-radius: 8px;
    background: var(--meter-off);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--ok);
    transition: width 0.12s;
  }
  .fill.warn {
    background: var(--warn);
  }
  .fill.bad {
    background: var(--bad);
  }
  .fill.muted {
    background: var(--text-3);
  }
  hr {
    border: none;
    border-top: 1px solid var(--line);
    margin: 2px 0;
    width: 100%;
  }
</style>
