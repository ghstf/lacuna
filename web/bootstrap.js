const welcome = document.getElementById("welcome");
const soundscape = document.getElementById("soundscape");
const button = document.getElementById("start");
const status = document.getElementById("status");
const base = new URL("./", import.meta.url);

async function load() {
  if (!window.crossOriginIsolated) {
    if (!window.isSecureContext || !navigator.serviceWorker) {
      throw new Error("Lacuna needs HTTPS or localhost and cross-origin isolation.");
    }

    // coi-serviceworker reloads the page once cross-origin isolation is ready.
    status.textContent = "Preparing audio…";
    return;
  }

  if (!window.AudioWorklet || !window.DecompressionStream) {
    throw new Error("This browser needs AudioWorklet and gzip streaming support.");
  }

  const response = await fetch(new URL("lacuna-build.json", base), {
    cache: "no-cache",
  });

  if (!response.ok) {
    throw new Error("Could not load the soundscape manifest.");
  }

  const manifest = await response.json();
  const configResponse = await fetch(new URL("config.toml", base), {
    cache: "no-cache",
  });

  if (!configResponse.ok) {
    throw new Error("Could not load config.toml.");
  }

  const config = await configResponse.text();
  const bindings = await import(new URL(manifest.module, base));
  const binary = await fetch(new URL(manifest.wasm, base));
  if (!binary.ok || !binary.body) {
    throw new Error("Could not download the soundscape.");
  }

  let received = 0;
  const stream = binary.body
    .pipeThrough(
      new TransformStream({
        transform(chunk, controller) {
          received += chunk.byteLength;
          const percent = Math.min(
            100,
            Math.round(received / manifest.compressed_bytes * 100),
          );
          status.textContent = `Loading the soundscape… ${percent}%`;
          controller.enqueue(chunk);
        },
      }),
    )
    .pipeThrough(new DecompressionStream("gzip"));
  await bindings.default({
    module_or_path: new Response(stream, {
      headers: { "Content-Type": "application/wasm" },
    }),
  });

  button.disabled = false;
  status.textContent = "Ready when you are.";

  button.addEventListener("click", () => {
    button.disabled = true;
    soundscape.hidden = false;

    try {
      // AudioContext must be created during the user's click.
      bindings.start(config);
      welcome.hidden = true;
      document.getElementById("lacuna").focus();
    } catch (error) {
      soundscape.hidden = true;
      button.disabled = false;
      status.textContent = `Could not start audio: ${error.message ?? error}`;
      console.error(error);
    }
  });
}

load().catch((error) => {
  status.textContent = error.message ?? String(error);
  console.error(error);
});
