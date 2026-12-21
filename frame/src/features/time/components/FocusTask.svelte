<!--
  The task a focus round is for: picked from Tasks before it starts, named
  on the card while it runs, and offered back as done or kept afterwards.
  Picking is optional; no task keeps the card as it was. The Tasks listing
  is opened only while picking or marking done.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { Cancel01Icon, Task01Icon } from "@hugeicons/core-free-icons";
  import * as m from "$shared/i18n/messages";
  import { focus } from "$domain/time";
  import type { TaskSession } from "$domain/resources";
  import {
    clearFocusTask,
    focusTask,
    followFocusRound,
    keepFocusTask,
    pickFocusTask,
  } from "$session/focus-task.svelte";
  import Button from "$shared/ui/Button";
  import Icon from "$shared/ui/Icon";

  let { profile }: { profile: string } = $props();

  let picking = $state(false);
  let query = $state("");
  let marking = $state(false);
  let failed = $state(false);

  let task = $derived(focusTask(profile));
  let session = $derived(focus.session());
  let running = $derived(session !== null);

  // The round a picked task belongs to, so its end can be offered back
  // even when the card was closed while it ran.
  $effect(() => {
    const round = session ? String(session.started_at ?? "") : null;
    untrack(() => followFocusRound(profile, round || null));
  });

  // The Tasks listing is heavy; it loads only while picking or marking
  // done, so the time chunks stay light for everyone else.
  let tasks = $state<TaskSession | null>(null);
  let open = $derived(
    (tasks?.rows ?? []).filter((row) => row.status !== "done" && !row.pending).slice(0, 8),
  );

  async function loadTasks(): Promise<TaskSession> {
    if (!tasks) {
      const { taskSession } = await import("$domain/resources");
      tasks = taskSession(profile, "focus");
    }
    return tasks;
  }

  $effect(() => {
    if (!picking) return;
    let owner: TaskSession | null = null;
    let live = true;
    void loadTasks().then((loaded) => {
      if (!live) return;
      owner = loaded;
      void owner.start();
    });
    return () => {
      live = false;
      owner?.stop();
    };
  });

  function search(value: string) {
    query = value;
    tasks?.search(value);
  }

  function pick(row: { id: string; title: string } | null) {
    pickFocusTask(profile, row);
    picking = false;
    query = "";
    tasks?.search("");
  }

  async function markDone() {
    if (!task || marking) return;
    marking = true;
    failed = false;
    const owner = await loadTasks().catch(() => null);
    try {
      if (!owner) throw new Error("tasks unavailable");
      await owner.start();
      await owner.reload();
      const row = owner.rows.find((row) => row.id === task.id);
      // Already done or gone elsewhere: the pick has nothing left to do.
      if (!row || row.status === "done" || (await owner.setStatus(task.id, "done"))) {
        clearFocusTask(profile);
      } else failed = true;
    } catch {
      failed = true;
    } finally {
      owner?.stop();
      marking = false;
    }
  }
</script>

{#if task?.finished && !running}
  <div class="task finished">
    <span class="title"
      ><Icon icon={Task01Icon} size={12} />{m.focus_task_finished({ title: task.title })}</span
    >
    <span class="choices">
      <Button size="compact" shape="capsule" pending={marking} onclick={() => void markDone()}
        >{m.focus_task_done()}</Button
      >
      <Button
        size="compact"
        shape="capsule"
        variant="secondary"
        onclick={() => keepFocusTask(profile)}>{m.focus_task_keep()}</Button
      >
    </span>
    {#if failed}<span class="error" role="alert">{m.focus_failed()}</span>{/if}
  </div>
{:else}
  <div class="task">
    <button
      type="button"
      class="pick"
      aria-expanded={picking}
      disabled={running}
      onclick={() => (picking = !picking)}
    >
      <Icon icon={Task01Icon} size={12} />
      <span class="label">{m.focus_task_choose()}</span>
      <span class="title">{task ? task.title : m.focus_task_none()}</span>
    </button>
    {#if task && !running}
      <button
        type="button"
        class="clear"
        aria-label={m.focus_task_clear()}
        title={m.focus_task_clear()}
        onclick={() => pick(null)}><Icon icon={Cancel01Icon} size={10} strokeWidth={2.2} /></button
      >
    {/if}
  </div>
  {#if picking && !running}
    <div class="picker">
      <input
        class="search"
        value={query}
        oninput={(event) => search(event.currentTarget.value)}
        placeholder={m.focus_task_search()}
        aria-label={m.focus_task_search()}
        spellcheck="false"
        autocomplete="off"
      />
      {#if open.length === 0}
        <p class="empty">{m.focus_task_empty()}</p>
      {:else}
        <ul>
          {#each open as row (row.id)}
            <li>
              <button type="button" onclick={() => pick(row)}>{row.title}</button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .task {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    max-width: 100%;
  }

  .finished {
    flex-wrap: wrap;
    gap: 6px;
  }

  .pick {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    padding: 2px 0;
    border: 0;
    background: none;
    color: var(--color-muted);
    font: inherit;
    font-size: var(--text-label);
    text-align: start;
    cursor: pointer;
  }

  .pick:disabled {
    cursor: default;
  }

  .pick:focus-visible {
    border-radius: 4px;
    outline: 2px solid var(--color-ring);
    outline-offset: 2px;
  }

  .label {
    flex: none;
    color: var(--color-faint);
  }

  .title {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    overflow: hidden;
    color: var(--color-text);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .clear {
    display: grid;
    flex: none;
    width: 16px;
    height: 16px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-capsule);
    background: transparent;
    color: var(--color-muted);
    place-items: center;
    cursor: pointer;
  }

  .clear:hover {
    background: var(--color-fill-hover);
    color: var(--color-text);
  }

  .clear:focus-visible {
    border-radius: 4px;
    outline: 2px solid var(--color-ring);
    outline-offset: 2px;
  }

  .choices {
    display: inline-flex;
    gap: 6px;
  }

  .error {
    color: var(--color-danger);
    font-size: var(--text-label);
  }

  .picker {
    display: grid;
    gap: 4px;
    width: min(260px, 100%);
    margin-block-start: 6px;
    padding: 8px;
    border-radius: var(--radius-inset);
    background: var(--row-hover);
  }

  .search {
    min-width: 0;
    height: 28px;
    padding-inline: 8px;
    border: 0;
    border-radius: var(--radius-inset);
    background: var(--color-card);
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-label);
    outline: none;
  }

  .picker ul {
    display: grid;
    gap: 1px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .picker li button {
    width: 100%;
    padding: 5px 8px;
    border: 0;
    border-radius: var(--radius-inset);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-label);
    text-align: start;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }

  .picker li button:hover,
  .picker li button:focus-visible {
    outline: none;
    background: var(--row-active);
  }

  .empty {
    margin: 0;
    padding: 4px 8px;
    color: var(--color-muted);
    font-size: var(--text-label);
  }
</style>
