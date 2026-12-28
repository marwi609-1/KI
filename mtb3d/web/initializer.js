// Von Trunk beim Laden des WASM-Moduls aufgerufen: meldet den Download an den Ladebalken.
export default function () {
  return {
    onProgress: ({ current, total }) => {
      if (total) dispatchEvent(new CustomEvent("mtb3d-download", { detail: Math.min(current / total, 1) }));
    },
    // Trunk schluckt den Fehler sonst, dann stünde der Balken einfach still.
    onFailure: (reason) => dispatchEvent(new ErrorEvent("error", { message: String(reason) })),
  };
}
