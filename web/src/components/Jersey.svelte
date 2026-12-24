<script lang="ts">
  // A jersey in a team's colors and pattern, with a number on it.
  import { PATTERNS, type Pattern } from "../lib/kit";
  import { ink } from "../lib/league";

  let { colors, pattern = "solid", number = "", label = "" }: { colors: [string, string]; pattern?: Pattern; number?: string | number; label?: string } = $props();
  const uid = $props.id();
  // The number sits on a patch of the first color, clear of the pattern.
  const BODY = "M30 4 L42 4 Q50 13 58 4 L70 4 L96 18 L88 40 L76 35 L76 88 L24 88 L24 35 L12 40 L4 18 Z";
</script>

<svg class="jersey" viewBox="0 0 100 92" aria-hidden="true">
  <clipPath id="{uid}-body"><path d="M24 12 H76 V88 H24 Z" /></clipPath>
  <path d={BODY} fill={colors[0]} />
  {#if pattern === "rim"}
    <path d="M24 80 H76 V88 H24 Z" fill={colors[1]} />
  {:else if pattern !== "solid"}
    <g clip-path="url(#{uid}-body)">
      <path d={PATTERNS[pattern]} transform="translate(24 12) scale(0.52 0.76)" fill={colors[1]} fill-rule="evenodd" opacity="0.8" />
    </g>
    <rect x="31" y="38" width="38" height="47" rx="6" fill={colors[0]} />
  {/if}
  <path d={BODY} fill="none" stroke={colors[1]} stroke-width="3" stroke-linejoin="round" />
  <path d="M24 35 L12 40 L4 18 L9 15.5 L16 34 Z" fill={colors[1]} opacity="0.85" />
  <path d="M76 35 L88 40 L96 18 L91 15.5 L84 34 Z" fill={colors[1]} opacity="0.85" />
  <path d="M42 4 Q50 13 58 4" fill="none" stroke={colors[1]} stroke-width="4" />
  <text x="50" y="66" text-anchor="middle" class="jnum" fill={colors[1]} stroke={ink(colors[1]) === "#fff" ? "#0006" : "#fff6"} stroke-width="1">{number}</text>
  <text x="50" y="80" text-anchor="middle" class="jpos" fill={colors[1]}>{label}</text>
</svg>
