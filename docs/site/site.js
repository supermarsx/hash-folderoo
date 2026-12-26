(() => {
"use strict";
const index = [
  [
    "Start here",
    "index.html",
    "inventory compare read-only getting started"
  ],
  [
    "Installation",
    "installation.html",
    "download package linux deb rpm apt dnf zypper portable msi exe pkg windows macos x64 arm64 sha256"
  ],
  [
    "Use cases",
    "use-cases.html",
    "migration backup duplicates cleanup"
  ],
  [
    "Command reference",
    "commands.html",
    "cli flags defaults"
  ],
  [
    "Command builder",
    "playground.html",
    "simulator preview clipboard examples"
  ],
  [
    "Architecture",
    "architecture.html",
    "end to end pipeline rust modules walk buffer CI release artifacts"
  ],
  [
    "Development",
    "development.html",
    "cargo tests config TOML YAML JSON build"
  ],
  [
    "Global options",
    "commands.html#global",
    "-h, --help / -V, --version --alg-list --config FILE"
  ],
  [
    "hashmap · Create an inventory",
    "commands.html#hashmap",
    "-p, --path DIR -o, --output FILE -f, --format json|csv -a, --algorithm NAME (alias --alg) --depth N / --strip-prefix PATH --exclude GLOB[,GLOB] --follow-symlinks --xof-length BYTES / --force-expand --progress / --silent --dry-run --threads N / --mem-mode MODE / --max-ram BYTES"
  ],
  [
    "compare · Compare folders or maps",
    "commands.html#compare",
    "--source PATH (alias --left) --target PATH (alias --right) -o, --output FILE / --format json|csv -a, --algorithm NAME (alias --alg)"
  ],
  [
    "copydiff · Preview or apply a copy plan",
    "commands.html#copydiff",
    "--source PATH (alias --src) / --target PATH (alias --dst) --plan FILE / --save-plan FILE --dry-run / --execute --resume -a, --algorithm NAME (alias --alg) --conflict skip|rename|overwrite --preserve-times --git-diff, --git-diff-body, --git-diff-context, --git-diff-output"
  ],
  [
    "removempty · Remove empty directories",
    "commands.html#removempty",
    "-p, --path DIR --dry-run --min-empty-depth N --exclude GLOB[,GLOB] --git-diff, --git-diff-body, --git-diff-context, --git-diff-output"
  ],
  [
    "renamer · Rename files",
    "commands.html#renamer",
    "-p, --path DIR --pattern VALUE / --regex / --replace VALUE --map FILE --dry-run (alias --preview) --git-diff, --git-diff-body, --git-diff-context, --git-diff-output"
  ],
  [
    "benchmark · Measure local hashing",
    "commands.html#benchmark",
    "--algorithm NAME --size BYTES"
  ],
  [
    "report · Read a saved JSON inventory",
    "commands.html#report",
    "--input FILE (alias --from-map) --format json|yaml|yml|csv|html --include KEY[,KEY] --top-n N"
  ],
  [
    "Shared diff and output behavior",
    "commands.html#diff-output",
    "--git-diff --git-diff-body --git-diff-context N --git-diff-output FILE"
  ]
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
    li.textContent = "No matching sections.";
    results.append(li);
  }
});
const scenario = document.querySelector("#scenario");
if (scenario) {
  const commands = {
    inventory: ["hash-folderoo hashmap --path ./sample --output ./inventory.json", "Illustration: the command would write an inventory of paths and content fingerprints to the example output file. This page does not write it."],
    compare: ["hash-folderoo compare --source ./before --target ./after", "Illustration: the command would report differences between the two sample folders without changing them."],
    report: ["hash-folderoo report --input ./inventory.json --include entries --top-n 10", "Illustration: the command would show the first ten entries of an existing inventory. It does not open a file from this page."]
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
