<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/stores";
  import { get } from "svelte/store";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { readDir, type DirEntry } from "@tauri-apps/plugin-fs";
  import { goto } from "$app/navigation";
//   import { lstat  } from "@tauri-apps/plugin-fs";
  import { readFile, stat} from "@tauri-apps/plugin-fs";
  import { confirm } from "@tauri-apps/plugin-dialog";

  // Local types (Tauri v2 runtime returns `path` even if types don't reflect that)
  type FsEntry = {
    name: string;
    path: string;
    isFile: boolean;
    isDirectory: boolean;
  };

  // route param
  let bucket: string = "";
  $: bucket = get(page).params.name ?? "";

  // state
  let objects: { key: string; size: number }[] = [];
  let loading = true;
  let status = "";
  let uploading = false;

  let showFolderModal = false;
//   let folderFiles: FolderEntry[] = [];
  let folderFiles = [] as any[];
  let folderSizeMB = 0;
  let tempFolderRoot = "";

  onMount(() => {
    loadObjects();
  });

  // load objects from backend
  async function loadObjects() {
    loading = true;
    status = "Loading objects…";
    try {
      const res = await invoke<{ key: string; size: number }[]>("list_objects", { bucket });
      objects = res ?? [];
      status = `${objects.length} objects`;
    } catch (err) {
      status = `Error loading objects: ${String(err)}`;
      objects = [];
    } finally {
      loading = false;
    }
  }

  // upload single file
//   async function uploadFile() {
//     try {
//       const picked = await open({ multiple: false, directory: false });
//       if (!picked) return;
//       const path = Array.isArray(picked) ? picked[0] : picked;
//       const key = path.split(/[/\\]/).pop() ?? path;
//       uploading = true;
//       status = `Uploading ${key}...`;
//       await invoke<string>("upload_file", { bucket, key, local_path: path });
//       status = `Uploaded ${key}`;
//       await loadObjects();
//     } catch (err) {
//       status = `Upload failed: ${String(err)}`;
//     } finally {
//       uploading = false;
//     }
//   }
    async function uploadFile() {
    try {
        const picked = await open({ multiple: false, directory: false });
        if (!picked) return;

        const path = Array.isArray(picked) ? picked[0] : picked;
        const key = path.split(/[/\\]/).pop() ?? path;

        uploading = true;
        status = `Uploading ${key}...`;

        await invoke("upload_file", {
        payload: {
            bucket,      // string
            key,         // string
            localPath: path  // camelCase!
        }
        });

        status = `Uploaded ${key}`;
        await loadObjects();
    } catch (err) {
        status = `❌ Upload failed: ${String(err)}`;
    } finally {
        uploading = false;
    }
    }

  // recursively walk directory using plugin-fs readDir (Tauri v2)
    
    async function walkDir(
        dirPath: string,
        base = ""
        ): Promise<{ bucket: string; key: string; local_path: string }[]> {
        const results: { bucket: string; key: string; local_path: string }[] = [];

        const entries = await readDir(dirPath); // ✔ no recursive option

        for (const entry of entries) {
            const fullPath = `${dirPath}/${entry.name}`;
            const meta = await stat(fullPath); // ✔ required for type detection

            if (meta.isDirectory) {
            // recursively walk deeper
            const sub = await walkDir(fullPath, `${base}${entry.name}/`);
            results.push(...sub);
            } else if (meta.isFile) {
            results.push({
                bucket,
                key: `${base}${entry.name}`,
                local_path: fullPath
            });
            }
        }

    return results;
    }


  // upload folder recursively

    async function uploadFolder() {
        try {
            const picked = await open({ directory: true, multiple: false });
            if (!picked) return;

            const root = Array.isArray(picked) ? picked[0] : picked;

            // folder name
            const parts = root.split(/[/\\]/);
            const parentName = parts[parts.length - 1];

            uploading = true;
            status = "Calculating folder size…";

            // 1. get folder size
            const totalBytes = await calculateFolderSize(root);
            const totalMB = (totalBytes / (1024 * 1024)).toFixed(2);

            // 2. get list of files
            const files = await walkDir(root, `${parentName}/`);

            // confirmation
            // const ok = await confirm(
            // `Upload folder "${parentName}"?\n\nFiles: ${files.length}\nTotal size: ${totalMB} MB`,
            // { title: "Upload Folder" }
            // );

            // if (!ok) {
            // status = "Upload cancelled.";
            // uploading = false;
            // return;
            // }

            // status = `Uploading ${files.length} files…`;

            // await invoke("upload_many", {
            //     payload: {
            //         entries: files.map((f) => ({
            //         bucket,
            //         key: f.key,
            //         localPath: f.local_path
            //         }))
            //     }
            //     });

            // status = `Uploaded ${files.length} files.`;
            // await loadObjects();

            // ⬇️ NEW — store for modal
            folderFiles = files;
            folderSizeMB = Number(totalMB);
            tempFolderRoot = root;

            // open modal
            showFolderModal = true;

            // stop here — modal handles upload
            return;
        } catch (err) {
            status = `❌ Folder upload failed: ${String(err)}`;
        } finally {
            uploading = false;
        }
    }

    async function confirmFolderUpload() {
        try {
            uploading = true;
            status = `Uploading ${folderFiles.length} files…`;

            await invoke("upload_many", {
            payload: {
                entries: folderFiles.map((f) => ({
                bucket,
                key: f.key,
                localPath: f.local_path
                }))
            }
            });

            status = `Uploaded ${folderFiles.length} files.`;
            await loadObjects();
        } catch (err) {
            status = `❌ Upload failed: ${String(err)}`;
        } finally {
            uploading = false;
            showFolderModal = false;
        }
    }

  // delete object
  async function deleteObject(key: string) {
    if (!confirm(`Delete object "${key}"?`)) return;
    try {
      await invoke<string>("delete_object", { bucket, key });
      status = `Deleted ${key}`;
      await loadObjects();
    } catch (err) {
      status = `Delete failed: ${String(err)}`;
    }
  }

  //calculate folder size
  async function calculateFolderSize(dirPath: string): Promise<number> {
    let total = 0;

    const entries = await readDir(dirPath);

    for (const entry of entries) {
        const full = `${dirPath}/${entry.name}`;

        if (entry.isDirectory) {
        total += await calculateFolderSize(full);
        } else if (entry.isFile) {
        const meta = await stat(full);
        total += meta.size ?? 0;
        }
    }

    return total;
    }

  function back() {
    goto("/");
  }
</script>


<main class="min-h-screen p-6 bg-gradient-to-b from-[#050505] to-[#0f0f11] text-gray-200 font-[Inter]">
  <div class="max-w-5xl mx-auto">

    <!-- header -->
    <div class="flex items-center justify-between mb-6">
      <div>
        <h1 class="text-lg font-semibold text-[#4D9EFF]">Bucket Explorer</h1>
        <div class="text-sm text-gray-400 mt-1">Bucket: <span class="text-gray-200 font-mono">{bucket}</span></div>
      </div>

      <div class="flex items-center gap-3">
        <button on:click={uploadFile} class="btn btn-success" disabled={uploading}>Upload File</button>
        <button on:click={uploadFolder} class="btn btn-primary" disabled={uploading}>Upload Folder</button>
        <button on:click={loadObjects} class="btn btn-muted">Refresh</button>
        <button on:click={back} class="btn btn-muted">Back</button>
      </div>
    </div>

    <!-- status -->
    <div class="mb-4 text-sm text-gray-300">
      {#if uploading}
        <span class="inline-flex items-center gap-2">
          <span class="w-4 h-4 border-2 border-[#4D9EFF] border-t-transparent rounded-full animate-spin"></span>
          {status}
        </span>
      {:else}
        <span>{status}</span>
      {/if}
    </div>

    <!-- objects list card -->
    <section class="bg-white/[0.02] border border-white/[0.05] rounded-xl p-4 shadow-md">
      {#if loading}
        <div class="py-8 flex justify-center">
          <div class="w-8 h-8 border-4 border-[#4D9EFF] border-t-transparent rounded-full animate-spin"></div>
        </div>
      {:else if objects.length === 0}
        <div class="py-8 text-center text-gray-400">No objects in this bucket.</div>
      {:else}
        <div class="space-y-2">
          {#each objects as obj (obj.key)}
            <div class="flex items-center justify-between p-3 rounded-md hover:bg-white/[0.02] transition">
              <div class="min-w-0">
                <div class="text-sm text-gray-100 truncate">{obj.key}</div>
                <div class="text-xs text-gray-500 mt-1">{obj.size} bytes</div>
              </div>

              <div class="flex items-center gap-2 ml-4">
                <!-- Placeholder for download in future -->
                <!-- <button class="btn btn-muted text-xs">Download</button> -->
                <button on:click={() => deleteObject(obj.key)} class="btn btn-danger text-xs">Delete</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>

  
</main>

{#if showFolderModal}
  <div class="fixed inset-0 bg-black/50 flex items-center justify-center z-50">
    <div class="bg-[#0f0f11] border border-white/10 rounded-xl p-6 w-96 shadow-xl">
      <h2 class="text-lg font-semibold text-gray-200 mb-4">Upload Folder</h2>

      <p class="text-gray-300 text-sm mb-2">
        Files: {folderFiles.length}
      </p>

      <p class="text-gray-300 text-sm mb-4">
        Size: {folderSizeMB} MB
      </p>

      <div class="flex justify-end gap-3">
        <button
          class="btn btn-muted"
          on:click={() => (showFolderModal = false)}
        >
          Cancel
        </button>

        <button
          class="btn btn-primary"
          on:click={confirmFolderUpload}
        >
          Upload
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- local button styles (matches your dashboard) -->
<style>
  .btn {
    @apply text-xs px-3 py-2 rounded-md font-medium transition-all border shadow-sm active:scale-95 focus:outline-none;
  }

  .btn-primary {
    @apply bg-[#1E3A8A] border-[#172554] text-gray-200 hover:bg-[#283f9f];
  }

  .btn-success {
    @apply bg-[#166534] border-[#064e3b] text-gray-200 hover:bg-[#1f7a45];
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

  /* Ensure small fonts and compact spacing for premium look */
  :global(body) {
    font-size: 13px;
  }
</style>
