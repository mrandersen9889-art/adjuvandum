<!--
  Books on this computer (end-of-build tidy-up, 2026-12-03). The Library's 412 books are
  too big for the installer, so they come apart from it: six downloads from the website,
  or a USB stick from another household. "Add the Library's books" finds them in a folder
  (zipped or not), checks each one, and copies in the good ones. "Copy the books to a
  stick" hands them on. The steps are written for a seventh-grade reader (author's request).
  Progress comes as events from the backend while a copy runs; nothing runs otherwise.
  Handed out with the installer in one folder (2026-12-04), the books are "waiting beside the
  installer": the box at the top adds them from there in one press.
-->
<script lang="ts">
  import { api, errorText, type AddBooksReport, type BooksProgress, type BooksStatus, type CopyBooksReport } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { onchange }: { onchange?: () => void } = $props();

  let st = $state<BooksStatus | null>(null);
  let error = $state('');
  let busy = $state<'add' | 'copy' | null>(null);
  let progress = $state<BooksProgress | null>(null);
  let added = $state<AddBooksReport | null>(null);
  let copied = $state<CopyBooksReport | null>(null);

  async function load() {
    try {
      st = await api.booksStatus();
    } catch (e) {
      error = errorText(e);
    }
  }
  load();
  // The six downloads beside the installer (author, 2026-12-04): the installer named their folder.
  let waiting = $state<string | null>(null);
  api.booksWaiting().then((w) => (waiting = w)).catch(() => {});
  async function forgetWaiting() {
    await api.booksWaitingClear().catch(() => {});
    waiting = null;
  }
  // A copy may still be running from before this screen was opened.
  api.booksProgress().then((p) => p && (progress = p)).catch(() => {});

  $effect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    Promise.resolve(api.onBooksProgress((p) => (progress = p))).then((u) => (gone ? u() : (stop = u)));
    return () => {
      gone = true;
      stop?.();
    };
  });

  const gb = (n: number) => (n / 1e9 < 0.1 ? '1 GB' : `${Math.ceil(n / 1e9)} GB`);
  const plural = (n: number, one: string, many = one + 's') => `${n} ${n === 1 ? one : many}`;

  async function addBooks(from: string | null = null) {
    error = '';
    added = null;
    copied = null;
    const folder = from ?? (await api.chooseFolder());
    if (!folder) return;
    busy = 'add';
    progress = null;
    try {
      added = await api.addBooks(folder);
      announce(`Added ${plural(added.added, 'book')}.`);
      await load();
      if (from) waiting = await api.booksWaiting().catch(() => null);
      onchange?.();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = null;
      progress = null;
    }
  }

  async function copyBooks() {
    error = '';
    added = null;
    copied = null;
    const folder = await api.chooseFolder();
    if (!folder) return;
    busy = 'copy';
    progress = null;
    try {
      copied = await api.copyBooks(folder);
      announce(`Copied ${plural(copied.copied, 'book')} to the stick.`);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = null;
      progress = null;
    }
  }
</script>

<section class="card" aria-labelledby="books-h">
  <h2 id="books-h">Books on this computer</h2>
  {#if !st}
    {#if error}<p class="error" role="alert">{error}</p>{:else}<p class="hint">Counting the books…</p>{/if}
  {:else}
    <p>
      {#if st.have === st.total}
        <strong>All {st.total} of the Library's books are on this computer.</strong>
      {:else}
        This computer has <strong>{st.have} of the Library's {st.total} books.</strong>
        {#if st.have === 0}The app does not come with them, because they are too big. Add them with the steps below.{/if}
      {/if}
    </p>
    <ul class="packs" aria-label="The six downloads">
      {#each st.packs as p (p.number)}
        <li>
          <span>{p.number}. {p.name}</span>
          <span class="count">{p.have === p.total ? 'All here' : `${p.have} of ${p.total}`}</span>
        </li>
      {/each}
    </ul>

    {#if waiting && st.have < st.total}
      <div class="waiting" role="region" aria-label="Books beside the installer">
        <p><strong>The Library's books are waiting beside the installer,</strong> in {waiting}.</p>
        <p>
          <button type="button" class="primary" onclick={() => addBooks(waiting)} disabled={busy !== null}>Add the books from there</button>
          <button type="button" onclick={forgetWaiting} disabled={busy !== null}>Don't ask again</button>
        </p>
        <p class="hint">The app checks every book before copying it in. This can take a few minutes. Keep the stick in until it is done.</p>
      </div>
    {/if}
    {#if st.have < st.total}
      <h3>How to add the books</h3>
      <ol class="steps">
        <li>
          Get the books. Download them from the Adjuvandum website, or get a USB stick from someone who has them. The
          downloads are zip files whose names start with <strong>Adjuvandum-Library</strong>. You only need the ones
          above that are not "All here."
        </li>
        <li>Save the downloads in one folder you can find again, such as Downloads. You do not need to unzip them.</li>
        <li>Click <strong>Add the Library's books</strong>, below.</li>
        <li>
          A window opens. Find the folder or the stick that holds the books. Click it once, then click
          <strong>Select Folder</strong>.
        </li>
        <li>Wait. The app checks every book to make sure it is whole, then copies it in. This can take a few minutes.</li>
        <li>When it is done, you may delete the downloads. The app keeps its own copy.</li>
      </ol>
    {/if}
    <p>
      <button type="button" class="primary" onclick={() => addBooks()} disabled={busy !== null}>
        {busy === 'add' ? 'Adding books…' : "Add the Library's books"}
      </button>
    </p>

    {#if busy && progress}
      <div class="progress" role="status">
        <progress max={Math.max(progress[1], 1)} value={progress[0]} aria-label={busy === 'add' ? 'Adding books' : 'Copying books'}></progress>
        <p class="hint">
          {#if progress[1] === 0}Looking for books…{:else}Book {Math.min(progress[0] + 1, progress[1])} of {progress[1]}{progress[2] ? `: ${progress[2]}` : ''}{/if}
        </p>
      </div>
    {/if}

    {#if added}
      <div class="result" role="status">
        <p>
          {#if added.added === 0 && added.already === 0 && added.damaged.length === 0}
            No books were found in that folder. Check that you picked the folder that holds the downloads, and try again.
          {:else}
            Added {plural(added.added, 'book')}.{#if added.already}
              {' '}{plural(added.already, 'book was', 'books were')} already here.{/if}
          {/if}
        </p>
        {#if added.damaged.length}
          <p class="warn">
            {added.damaged.length === 1 ? 'This book was damaged' : 'These books were damaged'}, so the app did not copy
            {added.damaged.length === 1 ? 'it' : 'them'}: {added.damaged.join('; ')}. Download that part again, or ask for a
            new copy.
          </p>
        {/if}
      </div>
    {/if}

    {#if st.have > 0}
      <h3>Give the books to another household</h3>
      <p>You need a USB stick with at least <strong>{gb(st.bytesHere)}</strong> of free space.</p>
      <ol class="steps">
        <li>Put the USB stick in this computer.</li>
        <li>Click <strong>Copy the books to a stick</strong>, below.</li>
        <li>
          A window opens. Click the stick. It may be called "USB Drive," or have a letter such as E:. Then click
          <strong>Select Folder</strong>.
        </li>
        <li>Wait until the app says it is done. Then take out the stick.</li>
      </ol>
      <p class="hint">
        The app puts the books in a folder called "Adjuvandum Library," with a note called "READ ME FIRST" that tells the
        other household what to do. If the copy stops part way, run it again: it picks up where it stopped.
      </p>
      <p>
        <button type="button" onclick={copyBooks} disabled={busy !== null}>
          {busy === 'copy' ? 'Copying books…' : 'Copy the books to a stick'}
        </button>
      </p>
      {#if copied}
        <div class="result" role="status">
          <p>
            Copied {plural(copied.copied, 'book')} into {copied.folder}.{#if copied.already}
              {' '}{plural(copied.already, 'book was', 'books were')} already on the stick.{/if}
            You can take out the stick now.
          </p>
          {#if copied.damaged.length}
            <p class="warn">
              Damaged on this computer, so not copied: {copied.damaged.join('; ')}. Add {copied.damaged.length === 1 ? 'it' : 'them'}
              again from a good copy.
            </p>
          {/if}
        </div>
      {/if}
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}
  {/if}
</section>

<style>
  .waiting {
    border: 2px solid var(--accent);
    border-radius: 0.3rem;
    padding: 0.5rem 0.8rem;
    margin: 0.75rem 0;
  }
  .waiting p {
    margin: 0.3rem 0;
  }
  .packs {
    list-style: none;
    padding: 0;
    margin: 0.5rem 0 1rem;
  }
  .packs li {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.25rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .count {
    white-space: nowrap;
  }
  .steps li {
    margin-bottom: 0.35rem;
  }
  progress {
    width: 100%;
    max-width: 30rem;
  }
  .warn {
    border-left: 0.3rem solid var(--accent);
    padding-left: 0.6rem;
  }
</style>
