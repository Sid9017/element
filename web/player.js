const canvas = document.querySelector("canvas");
const loading = document.querySelector("#loading");
const retry = document.querySelector("#retry");

/** How full the drop on the page is once everything has come in. The game fills the rest while it gets ready. */
const DOWNLOADED = 0.7;

function fill(part) {
  loading.style.setProperty("--level", part.toFixed(3));
  loading.setAttribute("aria-valuenow", Math.round(part * 100));
}
/** Shows an arrow to start over. The words for what went wrong go to the console. */
globalThis.elStopped = function () {
  loading.hidden = true;
  retry.hidden = false;
};
function fail(reason) {
  console.error("Elements stopped:", reason);
  elStopped();
}
retry.addEventListener("click", () => location.reload());
for (const kind of ["error", "unhandledrejection"]) {
  addEventListener(kind, event => {
    if ((event.error ?? event.reason) instanceof WebAssembly.RuntimeError) elStopped();
  });
}

let received = 0;
/** The content of a file as it comes in. */
async function download(path) {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`${path}: ${response.status} ${response.statusText}`);
  return response.body.pipeThrough(new TransformStream({
    transform(bytes, rest) {
      received += bytes.length;
      fill(DOWNLOADED * Math.min(1, received / loading.dataset.bytes));
      rest.enqueue(bytes);
    },
  }));
}
const downloads = Promise.all([
  download("./element.wasm").then(file =>
    WebAssembly.compileStreaming(new Response(file, { headers: { "Content-Type": "application/wasm" } }))),
  download("./assets.data").then(file =>
    new Response(file.pipeThrough(new DecompressionStream("gzip"))).arrayBuffer()),
]);
downloads.catch(fail);

var Module = {
  canvas,
  instantiateWasm(imports, start) {
    downloads.then(async ([program, files]) => {
      globalThis.elAssets = new Uint8Array(files);
      start(await WebAssembly.instantiate(program, imports));
    }).catch(fail);
  },
  onAbort: fail,
};
/** Called by the game every now and then while it gets ready, with the number of pieces that are done. */
globalThis.elPrepared = function (pieces) {
  fill(DOWNLOADED + (1 - DOWNLOADED) * (1 - Math.exp(-pieces / 200)));
};
globalThis.elScreen = function (screen, paused = false) {
  canvas.dataset.paused = String(paused);
  if (!canvas.dataset.screen && !globalThis.gizletInput?.hosted) canvas.focus();
  canvas.dataset.screen = screen;
  fill(1);
  loading.classList.add("done");
};
