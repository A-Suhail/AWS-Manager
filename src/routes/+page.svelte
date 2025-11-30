<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import SidebarItem from "$lib/SidebarItem.svelte";

  let sidebarOpen = true;

  let buckets: string[] = [];
  let status = "";
  let loading = true;
  let creating = false;
  let newBucket = "";

  // Modal state
  let showModal = false;
  let selectedBucket = "";
  let detailsLoading = false;
  let bucketDetails: any = null;

  // Load buckets on mount
  onMount(loadBuckets);

  async function loadBuckets(showLoading: boolean = true) {
      loading = true;

      try {
          if (showLoading) {
              status = "Loading buckets…";
          }

          buckets = await invoke<string[]>("list_buckets");

      } catch (err) {
          status = `❌ Failed to load buckets: ${String(err)}`;
      } finally {
          loading = false;

          // Only clear status if the caller requested a "loading" message
          if (showLoading) {
              status = "";
          }
      }
  }

  // async function loadBuckets() {
  //   loading = true;
  //   status = "Fetching buckets…";
  //   try {
  //     buckets = await invoke("list_buckets");
  //     status = `${buckets.length} buckets loaded.`;
  //   } catch (err) {
  //     status = `❌ ${String(err)}`;
  //   }
  //   loading = false;
  // }

  async function createBucket() {
    if (!newBucket.trim()) return;
    creating = true;

    try {
      await invoke("create_bucket", { name: newBucket });
      newBucket = "";
      await loadBuckets();
      status = "Bucket created.";
    } catch (err) {
      status = `❌ ${String(err)}`;
    }

    creating = false;
  }

  // async function deleteBucket(name: string) {
  //   if (!confirm(`Delete '${name}'?`)) return;

  //   try {
  //     await invoke("delete_bucket", { name });
  //     buckets = buckets.filter((b) => b !== name);
  //   } catch (err) {
  //     alert(err);
  //   }
  // }
  async function deleteBucket(name: string) {
    try {
        const msg = await invoke<string>("delete_bucket", { name });

        // show success message first
        status = `✅ ${msg}`;

        // refresh without clearing status
        await loadBuckets(false);

    } catch (err) {
        status = `❌ Delete failed: ${String(err)}`;
    }
}

  async function viewDetails(name: string) {
    showModal = true;
    detailsLoading = true;
    selectedBucket = name;

    try {
      bucketDetails = await invoke("get_bucket_details", { name });
    } catch (err) {
      bucketDetails = { error: String(err) };
    }

    detailsLoading = false;
  }
</script>

<!-- GLOBAL LAYOUT -->
<!-- <main class="min-h-screen bg-gradient-to-b from-[#050505] to-[#0f0f11] text-gray-200 font-[Inter] text-[13px] flex"> -->
 <main class="h-screen overflow-hidden bg-gradient-to-b from-[#050505] to-[#0f0f11] text-gray-200 font-[Inter] text-[13px] flex">

  <!-- SIDEBAR -->
  <aside
    class:w-[210px]={sidebarOpen}
    class:w-[70px]={!sidebarOpen}
    class="h-screen border-r border-white/[0.05] bg-black/30 backdrop-blur-xl transition-all duration-300"
  >

    <div class="p-4 flex items-center justify-between border-b border-white/[0.05]">
      {#if sidebarOpen}
        <div class="text-sm font-semibold tracking-tight text-[#4D9EFF]">AWS Console</div>
      {/if}

      <button
        on:click={() => (sidebarOpen = !sidebarOpen)}
        class="text-gray-400 hover:text-white text-xs"
      >
        {sidebarOpen ? "«" : "»"}
      </button>
    </div>

    <nav class="mt-4 space-y-[2px]">
      <SidebarItem icon="📦" label="S3 Buckets" selected collapsed={!sidebarOpen} />
      <SidebarItem icon="💻" label="EC2 Instances" collapsed={!sidebarOpen} />
      <SidebarItem icon="🔐" label="IAM Users" collapsed={!sidebarOpen} />
      <SidebarItem icon="⚙️" label="Settings" collapsed={!sidebarOpen} />
    </nav>

  </aside>

  <!-- MAIN -->
  <!-- <div class="flex-1 flex flex-col"> -->
  <div class="flex-1 flex flex-col overflow-y-auto">

    <!-- COMMAND BAR -->
    <header class="border-b border-white/[0.05] bg-black/20 backdrop-blur-xl sticky top-0 z-40">
      <div class="max-w-5xl mx-auto px-6 py-3 flex items-center justify-between">
        <input
          placeholder="⌘K Search everything..."
          class="w-80 bg-black/40 border border-white/10 rounded-md px-3 py-2 text-xs 
                 focus:ring-1 focus:ring-blue-500/40 outline-none placeholder-gray-500"
        />

        <button on:click={() => loadBuckets()} class="btn btn-primary">Refresh</button>
      </div>
    </header>

    <!-- CONTENT AREA -->
    <div class="max-w-5xl mx-auto px-6 py-6 space-y-8">

      <!-- CREATE BUCKET -->
      <section class="p-5 rounded-xl border border-white/[0.05] bg-white/[0.02] shadow-xl">
        <div class="text-[#4D9EFF] font-medium mb-3 text-sm flex items-center gap-2">
          <span class="text-base">＋</span> Create Bucket
        </div>

        <div class="flex gap-3">
          <input
            bind:value={newBucket}
            placeholder="bucket-name"
            class="flex-1 bg-black/30 border border-white/10 rounded-lg px-3 py-2
                   text-sm placeholder-gray-500 focus:ring-1 focus:ring-[#4D9EFF]"
          />

          <button on:click={createBucket} class="btn btn-success disabled:opacity-50">
            {creating ? "Creating..." : "Create"}
          </button>
        </div>
      </section>

      {#if status}
        <div class="mt-2">
          {#if status.startsWith("❌") || status.toLowerCase().includes("error")}
            <div class="p-3 rounded-md text-sm bg-red-500/10 border border-red-500/20 text-red-300">
              {status}
            </div>
          {:else}
            <div class="p-3 rounded-md text-sm bg-green-500/10 border border-green-500/20 text-green-300">
              {status}
            </div>
          {/if}
        </div>
      {/if}

      <!-- BUCKET LIST -->
      {#if loading}
        <div class="py-20 flex justify-center">
          <div class="w-7 h-7 border-4 border-[#4D9EFF] border-t-transparent rounded-full animate-spin"></div>
        </div>

      {:else if buckets.length === 0}
        <p class="text-gray-500 text-center py-20 text-sm">No buckets found.</p>

      {:else}
        <div class="grid sm:grid-cols-2 lg:grid-cols-3 gap-5">
          {#each buckets as b}
            <div
              class="p-5 rounded-xl bg-white/[0.03] border border-white/[0.05] shadow-xl
                     hover:bg-white/[0.06] hover:scale-[1.01] transition-all"
            >
              <h2 class="text-[#4D9EFF] font-medium text-sm break-all">{b}</h2>
              <p class="text-gray-500 text-[11px] mt-1">Manage this bucket</p>

              <div class="mt-4 flex flex-col gap-2">

                <!-- ⭐ NEW BUTTON (Navigate to Bucket Page) -->
                <a href={`/bucket/${b}`}>
                  <button class="btn btn-primary w-full">Open</button>
                </a>

                <button on:click={() => viewDetails(b)} class="btn btn-warning w-full">
                  Details
                </button>

                <button on:click={() => deleteBucket(b)} class="btn btn-danger w-full">
                  Delete
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <!-- MODAL -->
  {#if showModal}
    <div class="fixed inset-0 bg-black/70 flex items-center justify-center z-50">
      <div class="bg-[#111113] border border-white/[0.06] p-6 rounded-xl w-[330px] shadow-xl relative">

        <button
          on:click={() => (showModal = false)}
          class="btn btn-muted absolute top-3 right-3 px-2 py-1 text-[11px]"
        >
          ✖
        </button>

        <h2 class="text-[#4D9EFF] text-sm font-semibold mb-3">{selectedBucket}</h2>

        {#if detailsLoading}
          <div class="py-6 flex justify-center">
            <div class="w-6 h-6 border-4 border-[#4D9EFF] border-t-transparent rounded-full animate-spin"></div>
          </div>
        {:else if bucketDetails?.error}
          <p class="text-red-400 text-xs">{bucketDetails.error}</p>
        {:else}
          <div class="space-y-2 text-[12px] text-gray-300">
            <p><span class="text-gray-500">Region:</span> {bucketDetails.region}</p>
            <p><span class="text-gray-500">Created:</span> {bucketDetails.creation_date}</p>
          </div>
        {/if}
      </div>
    </div>
  {/if}
</main>

<style>
  .btn {
    @apply text-xs px-4 py-2 rounded-md font-medium transition-all border shadow-sm active:scale-95;
  }
  .btn-primary {
    @apply bg-[#1E3A8A] border-[#172554] text-gray-200 hover:bg-[#1e40af];
  }
  .btn-success {
    @apply bg-[#166534] border-[#064e3b] text-gray-200 hover:bg-[#15803d];
  }
  .btn-warning {
    @apply bg-[#92400E] border-[#78350f] text-gray-200 hover:bg-[#b45309];
  }
  .btn-danger {
    @apply bg-[#7F1D1D] border-[#661111] text-gray-200 hover:bg-[#991b1b];
  }
  .btn-muted {
    @apply bg-black/40 border-white/10 text-gray-300 hover:bg-black/50 hover:border-white/20;
  }
</style>
