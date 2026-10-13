<script lang="ts">
  let { base64, maxBytes = 2048 }: { base64: string; maxBytes?: number } = $props();

  const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  function decode(b64: string): Uint8Array {
    const clean = b64.replace(/[^A-Za-z0-9+/]/g, '');
    const out = new Uint8Array(Math.floor((clean.length * 3) / 4));
    let o = 0;
    let buffer = 0;
    let bits = 0;
    for (const ch of clean) {
      const v = B64.indexOf(ch);
      if (v < 0) continue;
      buffer = (buffer << 6) | v;
      bits += 6;
      if (bits >= 8) {
        bits -= 8;
        out[o++] = (buffer >> bits) & 0xff;
      }
    }
    return out.subarray(0, o);
  }

  const bytes = $derived(decode(base64).slice(0, maxBytes));
  const rows = $derived(
    Array.from({ length: Math.ceil(bytes.length / 16) }, (_, r) => {
      const slice = Array.from(bytes.slice(r * 16, r * 16 + 16));
      const hex = slice.map((b) => b.toString(16).padStart(2, '0')).join(' ');
      const ascii = slice.map((b) => (b >= 0x20 && b < 0x7f ? String.fromCharCode(b) : '.')).join('');
      return { offset: (r * 16).toString(16).padStart(8, '0'), hex, ascii };
    }),
  );
</script>

<div class="hex-wrap">
  <table class="hex">
    <tbody>
      {#each rows as row (row.offset)}
        <tr>
          <td class="offset">{row.offset}</td>
          <td class="hexcol">{row.hex}</td>
          <td class="ascii">{row.ascii}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if bytes.length === maxBytes}
    <div class="note">showing first {maxBytes} bytes</div>
  {/if}
</div>

<style>
  .hex-wrap {
    background: var(--color-panel);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    padding: 10px;
    overflow: auto;
    max-height: 60vh;
  }
  .hex {
    font-family: var(--font-mono);
    font-size: var(--text-code);
    border-collapse: collapse;
  }
  td {
    padding: 0 8px;
    white-space: pre;
  }
  .offset { color: var(--color-text-faint); }
  .hexcol { color: var(--color-syn-number); }
  .ascii { color: var(--color-text); }
  .note {
    color: var(--color-text-faint);
    font-family: var(--font-mono);
    font-size: 11px;
    padding-top: 6px;
  }
</style>
