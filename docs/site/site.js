(() => {
"use strict";
const index = [
 ["Start here","index.html","install inventory compare read-only checksum folder"],["Use cases","use-cases.html","migration backup duplicate large data report"],["Command reference","commands.html","hashmap compare copydiff removempty renamer benchmark report flags safety"],["Command builder","playground.html","simulator preview clipboard examples"],["Development","development.html","cargo tests release architecture config spec"]
];
const search = document.querySelector("#search");
const results = document.querySelector("#results");
search.addEventListener("input", () => {
  const words = search.value.toLowerCase().trim().split(/\s+/).filter(Boolean);
  results.replaceChildren();
  if (!words.length) return;
  for (const [label, href, terms] of index) {
    if (!words.every(word => (label + " " + terms).toLowerCase().includes(word))) continue;
    const li = document.createElement("li"), link = document.createElement("a");
    link.textContent = label;
    link.href = href;
    li.append(link); results.append(li);
  }
  if (!results.childElementCount) {
    const li = document.createElement("li");
    li.textContent = "No matching pages.";
    results.append(li);
  }
});
const scenario = document.querySelector("#scenario");
if (scenario) {
  const commands = {
    inventory: ["hash-folderoo hashmap --path ./sample --output ./inventory.json", "Illustration: the command would write an inventory of paths and content fingerprints to the example output file. This page does not write it."],
    compare: ["hash-folderoo compare --source ./before --target ./after", "Illustration: the command would report differences between the two sample folders without changing them."],
    report: ["hash-folderoo report --input ./inventory.json --include stats,duplicates,largest", "Illustration: the command would summarize an existing inventory. It does not open a file from this page."]
  };
  const output = document.querySelector("#command"), explanation = document.querySelector("#explanation");
  const render = () => { const [command, info] = commands[scenario.value]; output.textContent = command; explanation.textContent = info; };
  scenario.addEventListener("change", render);
  document.querySelector("#copy").addEventListener("click", async () => {
    const status = document.querySelector("#status");
    try { await navigator.clipboard.writeText(output.textContent); status.textContent = "Command copied."; }
    catch { status.textContent = "Clipboard unavailable. Select and copy the command above."; }
  });
  render();
}
})();
