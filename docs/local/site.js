"use strict";

const theme = document.getElementById("theme");
theme.hidden = false;
theme.addEventListener("click", () => {
  const dark = theme.getAttribute("aria-pressed") !== "true";
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  theme.setAttribute("aria-pressed", String(dark));
});

const filters = document.getElementById("filtros");
if (filters) {
  const groups = document.querySelectorAll(".group");
  const result = document.getElementById("resultados");
  const selected = { area: "", state: "" };
  filters.hidden = false;
  filters.addEventListener("click", (event) => {
    const button = event.target.closest("button[data-kind]");
    if (!button) return;
    const { kind, value } = button.dataset;
    selected[kind] = value;
    for (const sibling of button.parentElement.querySelectorAll("button")) {
      sibling.setAttribute("aria-pressed", String(sibling === button));
    }
    let count = 0;
    for (const group of groups) {
      let visible = 0;
      for (const feature of group.querySelectorAll(".feature")) {
        const matches = (!selected.area || group.dataset.area === selected.area) &&
          (!selected.state || feature.dataset.state === selected.state);
        feature.hidden = !matches;
        if (matches) visible++;
      }
      group.hidden = !visible;
      count += visible;
    }
    result.textContent = count === 1 ? "1 capacidad visible" : `${count} capacidades visibles`;
  });
}

function revealLayer() {
  const layer = document.getElementById(location.hash.slice(1));
  if (layer instanceof HTMLDetailsElement) layer.open = true;
}
revealLayer();
window.addEventListener("hashchange", revealLayer);
