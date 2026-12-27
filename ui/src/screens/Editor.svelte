<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { api, messageOf } from "../lib/api";
  import type { Place } from "../lib/bindings/Place";
  import type { PlaceInfo } from "../lib/bindings/PlaceInfo";
  import type { Structure as StructureDraft } from "../lib/bindings/Structure";
  import type { Trial } from "../lib/bindings/Trial";
  import { t, type Key } from "../lib/i18n";
  import NextButton from "../lib/NextButton.svelte";
  import Select from "../lib/Select.svelte";
  import { blankCard, isReady, KINDS, SPLITS, toCard, toStructure, type Card } from "../lib/structure";
  import { tree } from "../lib/tree";
  import Tree from "../lib/Tree.svelte";

  interface Props {
    draft: StructureDraft;
    places: PlaceInfo[];
    chosen: Place[];
    onsave: (draft: StructureDraft) => void;
    oncancel: () => void;
  }
  let { draft, places, chosen, onsave, oncancel }: Props = $props();

  // A copy to work on: nothing is kept until Save.
  const first = untrack(() => $state.snapshot(draft));
  const home = untrack(() => (chosen.includes("documents") ? "documents" : chosen[0])) ?? "documents";
  let name = $state(first.name);
  let leaveRest = $state(first.leaveRest);
  let cards = $state<Card[]>(first.folders.length > 0 ? first.folders.map(toCard) : [blankCard(home)]);
  const hasMore = (c: Card) =>
    !!(c.endings || c.years || c.from.length > 0 || c.bigger !== null || c.older !== null);
  const opened = new Set(untrack(() => cards.filter(hasMore).map((c) => c.key)));

  const place = (id: Place) => places.find((p) => p.place === id)?.label ?? t(`place.${id}`);
  // A structure may use a folder that this computer does not have.
  const placeChoices = $derived([...new Set([...places.map((p) => p.place), ...cards.map((c) => c.place)])]);

  // Count what each folder would get, a moment after the last change and one
  // count at a time.
  type Result = { trial?: Trial; keys: number[]; problem?: { key: number | null; text: string } };
  let result = $state.raw<Result>({ keys: [] });
  let counting = $state(false);
  let wanted: { draft: StructureDraft; keys: number[] } | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function count() {
    if (counting) return;
    counting = true;
    while (wanted) {
      const { draft: now, keys } = wanted;
      wanted = null;
      try {
        result = { keys, trial: keys.length > 0 ? await api.tryStructure(now, chosen) : undefined };
      } catch (e) {
        // "folder 2: …" is about the second one sent.
        const [, number, text] = /folder (\d+): (.*)$/s.exec(messageOf(e)) ?? [];
        result = {
          keys,
          problem: { key: number ? keys[Number(number) - 1]! : null, text: text ?? messageOf(e) },
        };
      }
    }
    counting = false;
  }
  // An effect, because what it starts is outside the page: asking the engine for
  // new counts, a moment after the last change.
  $effect(() => {
    const ready = $state.snapshot(cards).filter(isReady);
    const next = { draft: toStructure("", "-", ready, leaveRest), keys: ready.map((c) => c.key) };
    clearTimeout(timer);
    timer = setTimeout(() => {
      wanted = next;
      void count();
    }, 400);
  });
  onDestroy(() => {
    clearTimeout(timer);
    wanted = null;
  });

  const trialOf = (key: number) => {
    const i = result.keys.indexOf(key);
    return i < 0 ? undefined : result.trial?.folders[i];
  };
  /** The number on the card of the folder that takes files first. */
  const takerOf = (by: number | null) =>
    by === null ? 0 : cards.findIndex((c) => c.key === result.keys[by]) + 1;

  const shape = $derived.by(() => {
    const folders = new Map<string, { label: string; count: number | null; fill: number }>();
    const add = (parts: string[], n: number | null) => {
      const label = parts.join("/");
      const old = folders.get(label);
      const count = n === null ? (old?.count ?? null) : (old?.count ?? 0) + n;
      folders.set(label, { label, count, fill: count === 0 ? 0 : 1 });
    };
    for (const c of cards) {
      const base = [
        place(c.place),
        ...c.path
          .split("/")
          .map((p) => p.trim())
          .filter(Boolean),
      ];
      const n = trialOf(c.key)?.count ?? 0;
      add(base, n);
      if (c.split === "none") continue;
      const year = t("token.year");
      const inside = {
        year: [year],
        month: [year, `${year}-${t("token.month")}`],
        type: [t("token.ext")],
      }[c.split];
      add([...base, ...inside], null);
    }
    if (!leaveRest) add([place("downloads"), "Unsorted"], result.trial?.rest ?? 0);
    return tree([...folders.values()]);
  });

  let list: HTMLOListElement;
  function insert(at: number, card: Card) {
    cards.splice(at, 0, card);
    // Go straight to naming it.
    requestAnimationFrame(() => {
      const added = list.children[at];
      added?.scrollIntoView({ block: "nearest" });
      added?.querySelector<HTMLInputElement>("input.path")?.focus();
    });
  }
  function shift(i: number, by: number) {
    const [card] = cards.splice(i, 1);
    cards.splice(i + by, 0, card!);
  }
  const inside = (c: Card) =>
    blankCard(c.place, c.path.trim() ? `${c.path.trim().replace(/\/+$/, "")}/` : "");

  const unready = $derived(cards.findIndex((c) => !isReady(c)));
  const missing = $derived(
    !name.trim()
      ? t("editor.unnamed")
      : cards.length === 0
        ? t("editor.noFolders")
        : unready >= 0
          ? t("editor.unready", { number: unready + 1 })
          : "",
  );
</script>

{#snippet arrow(d: string)}
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path {d} /></svg>
{/snippet}

<section class="screen">
  <div class="scroll">
    <h1>{t(first.id ? "editor.edit" : "editor.new")}</h1>
    <p class="lead">{t("editor.lead")}</p>
    <div class="columns">
      <div class="work">
        <label class="field name">
          <span class="ask">{t("editor.name")}</span>
          <input type="text" maxlength="60" bind:value={name} />
        </label>
        <ol bind:this={list}>
          {#each cards as c, i (c.key)}
            {const n = $derived(i + 1)}
            {const got = $derived(trialOf(c.key))}
            <li class="card" aria-label={t("editor.folder", { number: n })}>
              <div class="where">
                <span class="badge" aria-hidden="true">{n}</span>
                <div class="field place">
                  <span>{t("editor.place")}</span>
                  <Select
                    bind:value={c.place}
                    label={t("editor.place")}
                    options={placeChoices.map((p) => ({ value: p, label: place(p) }))}
                  />
                </div>
                <label class="field grow">
                  <span>{t("editor.path")}</span>
                  <input
                    class="path"
                    type="text"
                    spellcheck="false"
                    placeholder={t("editor.pathPlaceholder")}
                    title={t("editor.pathHint")}
                    bind:value={c.path}
                  />
                </label>
                <div class="order">
                  <button
                    class="icon"
                    disabled={i === 0}
                    aria-label={t("editor.up", { number: n })}
                    title={t("editor.up", { number: n })}
                    onclick={() => shift(i, -1)}
                  >
                    {@render arrow("m3 10 5-5 5 5")}
                  </button>
                  <button
                    class="icon"
                    disabled={i === cards.length - 1}
                    aria-label={t("editor.down", { number: n })}
                    title={t("editor.down", { number: n })}
                    onclick={() => shift(i, 1)}
                  >
                    {@render arrow("m3 6 5 5 5-5")}
                  </button>
                  <button
                    class="icon"
                    aria-label={t("editor.remove", { number: n })}
                    title={t("editor.remove", { number: n })}
                    onclick={() => cards.splice(i, 1)}
                  >
                    {@render arrow("m4 4 8 8m0-8-8 8")}
                  </button>
                </div>
              </div>

              <fieldset>
                <legend class="ask">{t("editor.what")}</legend>
                <div class="chips">
                  {#each KINDS as kind (kind)}
                    <label class="chip">
                      <input type="checkbox" value={kind} bind:group={c.kinds} />
                      <span class="word">{t(`kinds.${kind}` as Key)}</span>
                    </label>
                  {/each}
                </div>
              </fieldset>

              <div class="grid">
                <label class="field">
                  <span class="ask">{t("editor.words")}</span>
                  <input type="text" placeholder={t("editor.wordsPlaceholder")} bind:value={c.words} />
                </label>
                <div class="field">
                  <span class="ask">{t("editor.split")}</span>
                  <Select
                    bind:value={c.split}
                    label={t("editor.split")}
                    options={SPLITS.map((split) => ({ value: split, label: t(`editor.split.${split}`) }))}
                  />
                </div>
              </div>
              {#if c.split === "year" || c.split === "month"}
                <p class="quiet">{t("editor.dateHint")}</p>
              {/if}

              <details open={opened.has(c.key)}>
                <summary>{t("editor.more")}</summary>
                <div class="grid">
                  <label class="field">
                    <span>{t("editor.endings")}</span>
                    <input type="text" placeholder={t("editor.endingsPlaceholder")} bind:value={c.endings} />
                  </label>
                  <label class="field">
                    <span>{t("editor.bigger")}</span>
                    <input type="number" min="0" bind:value={c.bigger} />
                  </label>
                  <label class="field">
                    <span>{t("editor.older")}</span>
                    <input type="number" min="0" bind:value={c.older} />
                  </label>
                  <label class="field">
                    <span>{t("editor.years")}</span>
                    <input type="text" placeholder={t("editor.yearsPlaceholder")} bind:value={c.years} />
                  </label>
                </div>
                <fieldset>
                  <legend>{t("editor.from")}</legend>
                  <div class="chips">
                    {#each placeChoices as p (p)}
                      <label class="chip">
                        <input type="checkbox" value={p} bind:group={c.from} />
                        <span>{place(p)}</span>
                      </label>
                    {/each}
                  </div>
                </fieldset>
                <p class="quiet">{t("editor.all")}</p>
              </details>

              <div class="result">
                <p>
                  {#if result.problem?.key === c.key}
                    <span class="problem">{result.problem.text}</span>
                  {:else if !isReady(c)}
                    <strong>{t("editor.empty")}</strong>
                  {:else if got}
                    {#if got.count > 0}
                      <strong class="number">{t("editor.count", { count: got.count })}</strong>
                      <span class="quiet samples">{got.samples.join(", ")}</span>
                    {:else}
                      {t("editor.none")}
                    {/if}
                    {#if got.taken > 0}
                      <span class="taken">
                        {t("editor.overlap", { count: got.taken, number: takerOf(got.takenBy) })}
                      </span>
                    {/if}
                  {/if}
                </p>
                <button class="button small" onclick={() => insert(i, inside(c))}>
                  {t("editor.inside")}
                </button>
              </div>
            </li>
          {/each}
        </ol>
        <button class="button" onclick={() => insert(cards.length, blankCard(cards.at(-1)?.place ?? home))}>
          {t("editor.add")}
        </button>

        <fieldset class="rest">
          <legend class="ask">{t("editor.rest")}</legend>
          <label><input type="radio" bind:group={leaveRest} value={true} />{t("editor.rest.leave")}</label>
          <label>
            <input type="radio" bind:group={leaveRest} value={false} />{t("editor.rest.unsorted")}
          </label>
          {#if result.trial}
            <p class="quiet number">{t("editor.restCount", { count: result.trial.rest })}</p>
          {/if}
        </fieldset>
      </div>
      <aside class="sheet">
        <h2>{t("editor.shape")}</h2>
        <Tree nodes={shape} label={t("editor.shape")} />
      </aside>
    </div>
  </div>
  <footer class="actions">
    <button class="button" onclick={oncancel}>{t("editor.cancel")}</button>
    <span class="gap" role="status">
      {#if result.problem && result.problem.key === null}{result.problem.text}
      {:else if missing}{missing}
      {:else if counting}{t("editor.counting")}{/if}
    </span>
    <NextButton
      label={t("editor.save")}
      disabled={!!missing}
      onclick={() => onsave(toStructure(first.id, name.trim(), $state.snapshot(cards), leaveRest))}
    />
  </footer>
</section>

<style>
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1.9fr) minmax(0, 1fr);
    gap: 28px;
    margin-top: 22px;
    align-items: start;
  }
  .work,
  ol {
    display: grid;
    gap: 18px;
  }
  .work > .button {
    justify-self: start;
  }
  .field {
    display: grid;
    gap: 4px;
    min-width: 0;
    font-size: 14px;
  }
  .field input {
    width: 100%;
    font-size: 15px;
  }
  .name {
    max-width: 420px;
  }
  .place {
    width: 150px;
  }
  .grow {
    flex: 1;
  }
  .ask {
    font: 700 16px/1.4 var(--display);
  }
  .card {
    display: grid;
    gap: 14px;
    padding: 24px;
    border: 0;
    border-radius: 32px;
    background: var(--sheet);
  }
  .where {
    display: flex;
    align-items: end;
    gap: 12px;
  }
  .badge {
    display: grid;
    place-items: center;
    flex: none;
    width: 42px;
    height: 42px;
    border: 0;
    border-radius: 50%;
    background: var(--move);
    color: var(--on-move);
    font: 800 19px/1 var(--display);
  }
  .order {
    display: flex;
    gap: 4px;
  }
  .icon {
    display: grid;
    place-items: center;
    width: 38px;
    height: 42px;
    border: 0;
    border-radius: 50%;
    background: none;
    cursor: pointer;
  }
  .icon:hover:not(:disabled) {
    background: var(--tone);
  }
  .icon:disabled {
    opacity: 0.3;
    cursor: default;
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 2.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  legend {
    padding: 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 8px;
  }
  .chip {
    position: relative;
    padding: 7px 16px;
    border: 0;
    border-radius: 18px;
    background: var(--tone);
    font-weight: 550;
    cursor: pointer;
  }
  .chip input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .chip:hover {
    background: color-mix(in srgb, var(--tone) 90%, var(--ink));
  }
  .chip:has(:checked) {
    background: var(--move);
    color: var(--on-move);
  }
  .chip:has(:focus-visible) {
    outline: 3px solid var(--focus);
    outline-offset: 3px;
  }
  .word {
    display: inline-block;
  }
  .word::first-letter {
    text-transform: uppercase;
  }
  summary {
    font-weight: 600;
    cursor: pointer;
  }
  details[open] {
    display: grid;
    gap: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
    gap: 12px;
  }
  details .grid {
    margin: 12px 0;
  }
  details p {
    margin-top: 10px;
    font-size: 14px;
  }
  .result {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }
  .result p {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .result .button {
    flex: none;
  }
  .samples {
    display: -webkit-box;
    font-size: 14px;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }
  .taken {
    display: block;
    margin-top: 6px;
    padding: 4px 10px;
    border-radius: 10px;
    background: var(--skip-soft);
    font-size: 14px;
  }
  .problem {
    color: var(--error);
    font-weight: 600;
  }
  .rest {
    display: grid;
    gap: 10px;
    padding-top: 8px;
  }
  .rest label {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }
  aside {
    position: sticky;
    top: 0;
    display: grid;
    gap: 10px;
    padding: 22px;
  }
  @media (max-width: 860px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
    }
  }
</style>
