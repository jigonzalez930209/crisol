<script setup lang="ts">
import { computed, ref } from 'vue'
import { useData, withBase } from 'vitepress'

/**
 * Every documentation scene, running the real library through WebAssembly, with the
 * scene, theme, style preset, and accent editable in place. Components and charts are
 * interactive inside the frame; the controls rebuild the frame with a different scene.
 */
const props = defineProps<{
  scene?: string
  theme?: string
  height?: string | number
}>()

const { isDark } = useData()
const scene = ref(props.scene ?? 'components')
const theme = ref(props.theme ?? (isDark.value ? 'github-dark' : 'github-light'))
const style = ref('default')
const accent = ref('')
const height = ref(Number(props.height ?? 520))
const revision = ref(0)

const scenes = [
  ['shell', 'Shell'],
  ['catalog', 'Catalog'],
  ['components', 'Components board'],
  ['buttons', 'Buttons'],
  ['inputs', 'Inputs'],
  ['display', 'Display'],
  ['toasts', 'Toasts'],
  ['menus', 'Menus'],
  ['overlays', 'Overlays'],
  ['settings', 'Settings'],
  ['icons', 'Icons'],
  ['style', 'Style presets'],
  ['accent', 'Accent'],
  ['plot', 'Plot'],
  ['plot-select', 'Plot selection'],
  ['plot-log', 'Log plot'],
  ['plot-bars', 'Bars'],
  ['plot-live', 'Live plot'],
  ['plot-series', 'Series editor'],
  ['plot-fits', 'Fits'],
  ['plot-big', 'Large series'],
  ['plot-types', 'Chart families'],
  ['plot-animations', 'Animations'],
  ['plot-chart-gallery', 'Chart gallery'],
  ['plot-3d', '3D plot'],
  ['plot-3d-surface', '3D surface'],
  ['plot-3d-bars', '3D bars'],
  ['plot-3d-helix', '3D helix'],
  ['charts', 'Chart gallery'],
  ['viewer', 'Viewer'],
] as const

const themes = [
  'github-light',
  'github-dark',
  'github-dark-dimmed',
  'dracula',
  'dracula-soft',
  'alucard',
  'one-dark-pro',
  'one-dark-pro-darker',
  'one-dark-pro-light',
]

const src = computed(() => {
  const query = new URLSearchParams({ scene: scene.value, theme: theme.value, style: style.value, embedded: '1' })
  if (accent.value.trim()) query.set('accent', accent.value.trim().replace('#', ''))
  return withBase(`/demo/index.html?${query.toString()}`)
})

function reload() {
  revision.value += 1
}

function open() {
  window.open(src.value, '_blank', 'noopener')
}
</script>

<template>
  <figure class="wb-playground">
    <div class="wb-playground-controls" role="group" aria-label="Playground controls">
      <label>
        <span>Scene</span>
        <select v-model="scene">
          <option v-for="[value, label] in scenes" :key="value" :value="value">{{ label }}</option>
        </select>
      </label>
      <label>
        <span>Theme</span>
        <select v-model="theme">
          <option v-for="value in themes" :key="value" :value="value">{{ value }}</option>
        </select>
      </label>
      <label>
        <span>Style</span>
        <select v-model="style">
          <option value="default">default</option>
          <option value="compact-sharp">compact-sharp</option>
          <option value="comfortable-rounded">comfortable-rounded</option>
          <option value="large-borderless">large-borderless</option>
        </select>
      </label>
      <label>
        <span>Accent</span>
        <input v-model="accent" type="text" inputmode="text" placeholder="58a6ff" maxlength="7" />
      </label>
      <label>
        <span>Height</span>
        <input v-model.number="height" type="range" min="320" max="900" step="20" />
      </label>
      <span class="wb-playground-actions">
        <button type="button" @click="reload">Apply</button>
        <button type="button" @click="open">Open ↗</button>
      </span>
    </div>
    <div class="wb-playground-stage" :style="{ '--wb-playground-height': `${height}px` }">
      <iframe :key="revision" :src="src" title="Crisol interactive playground" allow="clipboard-read; clipboard-write" />
    </div>
    <figcaption>Edit the scene, theme, style, or accent and press Apply. The frame is the real library.</figcaption>
  </figure>
</template>

<style scoped>
.wb-playground {
  margin: 1.5rem 0;
}
.wb-playground-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 0.75rem;
  padding: 0.75rem;
  border: 1px solid var(--vp-c-divider);
  border-bottom: 0;
  border-radius: 8px 8px 0 0;
  background: var(--vp-c-bg-soft);
  font-size: 0.85rem;
}
.wb-playground-controls label {
  display: grid;
  gap: 0.25rem;
}
.wb-playground-controls select,
.wb-playground-controls input[type='text'] {
  min-width: 9rem;
  padding: 0.35rem 0.5rem;
  border: 1px solid var(--vp-c-divider);
  border-radius: 4px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
}
.wb-playground-controls input[type='range'] {
  width: 9rem;
}
.wb-playground-actions {
  display: flex;
  gap: 0.4rem;
}
.wb-playground-actions button {
  padding: 0.35rem 0.7rem;
  border: 1px solid var(--vp-c-divider);
  border-radius: 4px;
  background: var(--vp-c-bg);
  color: var(--vp-c-text-1);
  cursor: pointer;
}
.wb-playground-stage {
  height: var(--wb-playground-height);
  border: 1px solid var(--vp-c-divider);
  border-radius: 0 0 8px 8px;
  overflow: hidden;
}
.wb-playground-stage iframe {
  width: 100%;
  height: 100%;
  border: 0;
}
.wb-playground figcaption {
  margin-top: 0.5rem;
  color: var(--vp-c-text-2);
  font-size: 0.85rem;
}
</style>
