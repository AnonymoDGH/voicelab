<script lang="ts">
  // A shortcut field you fill by pressing the keys, in the format the backend registers
  // ("CommandOrControl+Alt+V"). Esc cancels; Backspace or Delete clears it.
  let {
    value,
    onChange,
    placeholder = "Sin atajo",
    allowEmpty = true,
  }: { value: string; onChange: (v: string) => void; placeholder?: string; allowEmpty?: boolean } = $props();

  let listening = $state(false);
  let hint = $state("");

  const NAMED: Record<string, string> = {
    Space: "Space",
    Enter: "Enter",
    Tab: "Tab",
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
    Insert: "Insert",
    Minus: "-",
    Equal: "=",
    Comma: ",",
    Period: ".",
    Slash: "/",
    Semicolon: ";",
    Quote: "'",
    Backquote: "`",
    BracketLeft: "[",
    BracketRight: "]",
    Backslash: "\\",
  };

  function keyName(code: string): string | null {
    if (/^Key[A-Z]$/.test(code)) return code.slice(3);
    if (/^Digit\d$/.test(code)) return code.slice(5);
    if (/^F([1-9]|1\d|2[0-4])$/.test(code)) return code;
    if (/^Numpad\d$/.test(code)) return `Num${code.slice(6)}`;
    return NAMED[code] ?? null;
  }

  function onKey(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return;
    if (e.key === "Escape") return stop();
    if ((e.key === "Backspace" || e.key === "Delete") && allowEmpty) {
      onChange("");
      return stop();
    }
    const key = keyName(e.code);
    if (!key) {
      hint = "Esa tecla no se puede usar";
      return;
    }
    const mods = [e.ctrlKey || e.metaKey ? "CommandOrControl" : "", e.altKey ? "Alt" : "", e.shiftKey ? "Shift" : ""].filter(Boolean);
    if (mods.length === 0 && !/^F\d+$/.test(key)) {
      hint = "Añade Ctrl, Alt o Mayús (o usa una tecla F)";
      return;
    }
    onChange([...mods, key].join("+"));
    stop();
  }

  function stop() {
    listening = false;
    hint = "";
  }

  const shown = (v: string) => v.replace("CommandOrControl", "Ctrl").replaceAll("+", " + ");
</script>

<div class="wrap">
  <button class="key mono" class:listening type="button" onclick={() => (listening = true)} onkeydown={listening ? onKey : undefined} onblur={stop}>
    {#if listening}
      Pulsa la combinación…
    {:else if value}
      {shown(value)}
    {:else}
      <span class="empty">{placeholder}</span>
    {/if}
  </button>
  {#if value && allowEmpty && !listening}
    <button class="clear" type="button" aria-label="Quitar atajo" onclick={() => onChange("")}>×</button>
  {/if}
  {#if hint}<span class="hint">{hint}</span>{/if}
</div>

<style>
  .wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .key {
    min-width: 200px;
    text-align: left;
    background: var(--surface-2);
  }
  .key.listening {
    border-color: var(--signal);
    box-shadow: inset 0 0 0 1px var(--signal);
    color: var(--signal);
  }
  .empty {
    color: var(--text-3);
  }
  .clear {
    padding: 6px 10px;
    line-height: 1;
  }
  .hint {
    font-size: 12px;
    color: var(--warn);
  }
</style>
