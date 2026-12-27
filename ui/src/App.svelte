<script lang="ts">
  import { api, messageOf } from "./lib/api";
  import type { Finished } from "./lib/bindings/Finished";
  import type { Place } from "./lib/bindings/Place";
  import type { Request as PlanRequest } from "./lib/bindings/Request";
  import type { PlanView } from "./lib/bindings/PlanView";
  import type { Progress } from "./lib/bindings/Progress";
  import type { Run } from "./lib/bindings/Run";
  import type { RunSummary } from "./lib/bindings/RunSummary";
  import type { Settings as SettingsData } from "./lib/bindings/Settings";
  import type { Start } from "./lib/bindings/Start";
  import type { Structure as StructureDraft } from "./lib/bindings/Structure";
  import type { Theme } from "./lib/bindings/Theme";
  import type { UndoScope } from "./lib/bindings/UndoScope";
  import { t } from "./lib/i18n";
  import Logo from "./lib/Logo.svelte";
  import { excluded, nothingUnticked, tally } from "./lib/selection";
  import Steps, { type Step } from "./lib/Steps.svelte";
  import { fits } from "./lib/structure";
  import { applyTheme } from "./lib/theme";
  import Activity from "./screens/Activity.svelte";
  import Editor from "./screens/Editor.svelte";
  import History from "./screens/History.svelte";
  import Places from "./screens/Places.svelte";
  import Preview from "./screens/Preview.svelte";
  import Settings from "./screens/Settings.svelte";
  import Structure from "./screens/Structure.svelte";
  import Summary from "./screens/Summary.svelte";

  interface Work {
    undoing: boolean;
    from: Record<string, number>;
    to: Record<string, number>;
    planId: string | null;
    job: (progress: (p: Progress) => void) => Promise<Finished>;
  }
  type Screen =
    | { at: "places" | "structure" | "preview" | "settings" }
    | { at: "editor"; draft: StructureDraft }
    | { at: "run"; work: Work }
    | { at: "summary"; summary: RunSummary }
    | { at: "history"; runs: Run[] };

  let screen = $state.raw<Screen>({ at: "places" });
  let info = $state<Start | null>(null);
  let chosen = $state<Place[]>([]);
  let preset = $state("simple-by-type");
  let plan = $state.raw<PlanView | null>(null);
  let unticked = $state(nothingUnticked());
  let scanning = $state<number | null>(null);
  let error = $state("");

  const fresh = (): Omit<PlanRequest, "preset" | "places"> => ({
    collision: "suffix",
    answers: {},
    choices: {},
    redirects: {},
  });
  let details = $state(fresh());
  const request = $derived<PlanRequest>({ ...details, preset, places: chosen });
  const placesInScope = $derived(info?.places.filter((p) => chosen.includes(p.place)) ?? []);

  function fail(e: unknown) {
    error = t("app.failed", { message: messageOf(e) });
  }

  async function attempt(job: () => Promise<void>) {
    error = "";
    try {
      await job();
    } catch (e) {
      fail(e);
    }
  }

  void attempt(async () => {
    info = await api.start();
    applyTheme(info.settings.theme);
    chosen = info.places.map((p) => p.place);
  });

  const makePlan = (change?: Partial<PlanRequest>) =>
    attempt(async () => {
      const next = change ? { ...request, ...change } : { ...request, ...fresh() };
      scanning = 0;
      try {
        plan = await api.plan(next, (count) => {
          if (scanning !== null) scanning = count;
        });
      } finally {
        scanning = null;
      }
      const { preset: _, places: __, ...rest } = next;
      details = rest;
      // File numbers belong to one plan; folders keep their ticks.
      unticked = change ? { ...unticked, rows: new Map() } : nothingUnticked();
      screen = { at: "preview" };
    });

  function go() {
    if (!plan) return;
    const { id } = plan;
    const { from, to } = tally(plan, unticked);
    const skip = excluded(unticked);
    screen = {
      at: "run",
      work: { undoing: false, from, to, planId: id, job: (p) => api.execute(id, skip, p) },
    };
  }

  const saveStructure = (draft: StructureDraft) =>
    attempt(async () => {
      preset = await api.saveStructure(draft);
      info = await api.start();
      screen = { at: "structure" };
      await makePlan();
    });
  const deleteStructure = (id: string) =>
    attempt(async () => {
      await api.deleteStructure(id);
      if (preset === id) preset = "simple-by-type";
      info = await api.start();
    });

  function undo(run: number, scope: UndoScope, from: Record<string, number>) {
    screen = {
      at: "run",
      work: { undoing: true, from, to: {}, planId: null, job: (p) => api.undo(run, scope, p) },
    };
  }

  const openRun = (run: number) =>
    attempt(async () => {
      screen = { at: "summary", summary: await api.runSummary(run) };
      if (info) info.firstRun = false;
    });
  const openHistory = () =>
    attempt(async () => {
      screen = { at: "history", runs: await api.history() };
    });

  function saveSettings(settings: SettingsData) {
    attempt(async () => {
      await api.saveSettings(settings);
      if (info) info.settings = settings;
      screen = { at: "places" };
    });
  }
  const setTheme = (theme: Theme) =>
    attempt(async () => {
      if (!info) return;
      applyTheme(theme);
      info.settings.theme = theme;
      await api.saveSettings(info.settings);
    });
  async function openSettings() {
    await attempt(async () => {
      // Folders may have been marked while checking a plan.
      info = { ...(await api.start()) };
      screen = { at: "settings" };
    });
  }

  // The steps at the top and the big button at the bottom do the same things.
  const order = ["places", "structure", "preview", "run"] as const;
  const step = $derived(screen.at === "editor" ? 1 : order.indexOf(screen.at as (typeof order)[number]));
  const still = $derived(screen.at === "run" || screen.at === "editor" || scanning !== null);
  let preview = $state<Preview>();
  const next = $derived.by(() => {
    if (screen.at === "places" && chosen.length > 0) return () => (screen = { at: "structure" });
    if (screen.at === "structure") {
      const picked = info?.presets.find((p) => p.id === preset);
      return picked && fits(picked, chosen) ? () => makePlan() : null;
    }
    if (screen.at === "preview" && plan && tally(plan, unticked).total > 0) return () => preview?.go();
    return null;
  });
  const back = { places: "places", structure: "structure", preview: "preview" } as const;
  const steps = $derived(
    order.map((name, i): Step => {
      if (still || i > step + 1) return { name, open: null };
      if (i === step + 1) return { name, open: next };
      return { name, open: name === "run" ? null : () => (screen = { at: back[name] }) };
    }),
  );
  const locked = $derived(
    t(screen.at === "editor" ? "steps.editing" : still ? "steps.running" : "steps.locked"),
  );

  // Move focus to the new screen's heading so keyboards and readers follow.
  let main = $state<HTMLElement>();
  // An effect, because the heading only exists once the screen is drawn.
  $effect(() => {
    void screen.at;
    const heading = main?.querySelector("h1");
    heading?.setAttribute("tabindex", "-1");
    heading?.focus({ preventScroll: true });
  });
</script>

<div class="frame">
  <nav>
    <strong class="brand"><Logo size={42} />{t("app.name")}</strong>
    <span class="gap"></span>
    <button class="button small" disabled={still} onclick={openHistory}>
      {t("app.history")}
    </button>
    <button class="button small" disabled={still} onclick={openSettings}>
      {t("app.settings")}
    </button>
  </nav>
  {#if step >= 0}<div class="steps"><Steps {steps} current={step} {locked} /></div>{/if}
  <div role="alert">
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  <main bind:this={main}>
    {#if info}
      {#if screen.at === "places"}
        <Places places={info.places} bind:chosen onnext={() => (screen = { at: "structure" })} />
      {:else if screen.at === "structure"}
        <Structure
          presets={info.presets}
          places={info.places}
          {chosen}
          bind:preset
          {scanning}
          onback={() => (screen = { at: "places" })}
          onnext={() => makePlan()}
          onedit={(draft) => (screen = { at: "editor", draft })}
          ondelete={deleteStructure}
        />
      {:else if screen.at === "editor"}
        <Editor
          draft={screen.draft}
          places={info.places}
          {chosen}
          onsave={saveStructure}
          oncancel={() => (screen = { at: "structure" })}
        />
      {:else if screen.at === "preview" && plan}
        <!-- A new plan starts with everything folded, as if first opened. -->
        {#key plan.id}
          <Preview
            bind:this={preview}
            {plan}
            {request}
            {unticked}
            places={placesInScope}
            firstRun={info.firstRun}
            busy={scanning !== null}
            onreplan={makePlan}
            onback={() => (screen = { at: "structure" })}
            ongo={go}
            onerror={fail}
          />
        {/key}
      {:else if screen.at === "run"}
        <Activity
          {...screen.work}
          onfinish={(result) => openRun(result.run)}
          onerror={(e) => {
            fail(e);
            screen = { at: "places" };
          }}
        />
      {:else if screen.at === "summary"}
        {const summary = $derived(screen.summary)}
        {#key summary}
          <Summary
            {summary}
            onundo={(scope, { from }) => undo(summary.run.id, scope, from)}
            onagain={() => (screen = { at: "places" })}
            onclose={openHistory}
            onerror={fail}
          />
        {/key}
      {:else if screen.at === "history"}
        <History
          runs={screen.runs}
          presets={info.presets}
          onopen={openRun}
          onclose={() => (screen = { at: "places" })}
        />
      {:else if screen.at === "settings"}
        <Settings
          settings={info.settings}
          ontheme={setTheme}
          onsave={saveSettings}
          onclose={() => (screen = { at: "places" })}
        />
      {/if}
    {/if}
  </main>
</div>

<style>
  .frame {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  nav {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 36px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font: 800 26px/1 var(--display);
    letter-spacing: -0.02em;
  }
  .gap {
    flex: 1;
  }
  .steps {
    padding: 4px 36px 12px;
  }
  main {
    flex: 1;
    min-height: 0;
  }
  main :global(h1:focus) {
    outline: none;
  }
  .error {
    padding: 10px 36px;
    background: var(--error-soft);
    color: var(--error);
    font-weight: 600;
  }
</style>
