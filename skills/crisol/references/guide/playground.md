# Playground

> Edit every component and chart live in the browser. Live page: <https://jigonzalez930209.github.io/crisol/guide/playground.html>

The frames below run the real Crisol library through WebAssembly. Pick any scene,
switch the theme, style preset, or accent, and press **Apply**. The components and charts
inside the frame are interactive too: type in inputs, drag plots, open menus, and change
the chart controls without leaving the page.

## Components

<Playground scene="components" height="620" />

## Inputs and overlays

<Playground scene="inputs" height="560" />

## Plot editor

<Playground scene="plot-series" height="620" />

## Chart families

<Playground scene="plot-types" height="680" />

## 3D charts

<Playground scene="plot-3d" height="680" />

## Every scene

The **Scene** selector contains the shell, catalog, every component group, every chart
family, the 3D views, and the data viewer. Each one is an editable live application, not
a screenshot.

The query parameters used by the frame are the same ones the
[`crisol-web`](https://github.com/jigonzalez930209/crisol/tree/main/web) crate documents:

```text
/demo/index.html?scene=plot-series&theme=dracula&style=compact-sharp&accent=58a6ff
```
