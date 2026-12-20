const welcome = document.getElementById("welcome");
const instrument = document.getElementById("instrument");
const button = document.getElementById("start");
const status = document.getElementById("status");
const volume = document.getElementById("volume");
const volumeValue = document.getElementById("volume-value");
const mute = document.getElementById("mute");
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
    throw new Error("Could not load the instrument manifest.");
  }

  const manifest = await response.json();
  const bindings = await import(new URL(manifest.module, base));
  const binary = await fetch(new URL(manifest.wasm, base));
  if (!binary.ok || !binary.body) {
    throw new Error("Could not download the instrument.");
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
          status.textContent = `Loading the instrument… ${percent}%`;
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
    instrument.hidden = false;

    try {
      // AudioContext must be created during the user's click.
      bindings.start();
      welcome.hidden = true;
      volume.addEventListener("input", () => {
        const value = Number(volume.value);
        const percent = Math.round(value * 100);
        volume.style.setProperty("--volume", `${percent}%`);
        volumeValue.value = `${percent}%`;
        bindings.set_volume(value);
      });

      function setMuted(muted) {
        bindings.set_muted(muted);
        mute.setAttribute("aria-pressed", String(muted));
        mute.textContent = muted ? "Unmute" : "Mute";
      }

      mute.addEventListener("click", () =>
        setMuted(mute.getAttribute("aria-pressed") !== "true"),
      );

      window.addEventListener(
        "keydown",
        (event) => {
          if (event.key === "Escape") {
            setMuted(true);
          }
        },
        { capture: true },
      );
    } catch (error) {
      instrument.hidden = true;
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
