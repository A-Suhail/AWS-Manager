<script lang="ts">
  export let icon: string;
  export let label: string;
  export let selected: boolean = false;
  export let collapsed: boolean = false;

  function classes() {
    return `
      flex items-center gap-2 cursor-pointer px-4 py-3 text-[12px]
      transition-all border-l-[3px]
      ${selected ? "border-[#4D9EFF] text-gray-100 bg-white/[0.06]" : "border-transparent text-gray-400 hover:text-gray-200 hover:bg-white/[0.04]"}
      ${collapsed ? "justify-center px-2" : ""}
    `;
  }
</script>

<div class={classes()}>
  <span class="text-sm">{icon}</span>

  {#if !collapsed}
    <span>{label}</span>
  {/if}
</div>
