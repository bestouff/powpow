"use strict";

function markdownImageSize(bytes) {
  const megabytes = bytes >= 1024 * 1024;
  return (bytes / (megabytes ? 1024 * 1024 : 1024)).toLocaleString("fr-FR", {
    maximumFractionDigits: megabytes ? 2 : 1,
  }) + (megabytes ? " Mo" : " Ko");
}

function markdownImageDimensions(width, height, edge) {
  const scale = Math.min(1, edge / Math.max(width, height));
  return { width: Math.max(1, Math.round(width * scale)), height: Math.max(1, Math.round(height * scale)) };
}

// Return the chosen file, or null when the user skips this image.
async function prepareMarkdownImage(root, file) {
  if (file.size < Number(root.dataset.imagePromptBytes)) return file;
  const limit = Number(root.dataset.imageMaxBytes);
  const dialog = root.querySelector(".md-resize");
  const dimension = dialog.querySelector("[data-md-dimension]");
  const quality = dialog.querySelector("[data-md-quality]");
  const dimensions = dialog.querySelector(".md-resize-dimensions");
  const qualityLabel = dialog.querySelector(".md-resize-quality");
  const preview = dialog.querySelector(".md-resize-preview");
  const image = preview.querySelector("img");
  const size = dialog.querySelector(".md-resize-size");
  const status = dialog.querySelector(".md-resize-status");
  const apply = dialog.querySelector("[data-md-use-resized]");
  const original = dialog.querySelector("[data-md-keep-original]");
  const cancel = dialog.querySelector("[data-md-resize-cancel]");
  const zoom = dialog.querySelector("[data-md-resize-zoom]");
  const description = dialog.querySelector(".md-resize-original");
  let bitmap = null;
  let candidate = null;
  let previewUrl = null;
  let revision = 0;
  let timer = null;
  let active = true;
  const listeners = [];

  return new Promise(resolve => {
    function listen(element, event, handler) {
      element.addEventListener(event, handler);
      listeners.push(() => element.removeEventListener(event, handler));
    }

    function finish(chosen) {
      if (!active) return;
      active = false;
      revision++;
      clearTimeout(timer);
      listeners.forEach(remove => remove());
      image.removeAttribute("src");
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      bitmap?.close();
      dialog.close();
      resolve(chosen);
    }

    function labels() {
      const target = markdownImageDimensions(bitmap.width, bitmap.height, Number(dimension.value));
      dimensions.textContent = target.width + " × " + target.height + " px";
      qualityLabel.textContent = quality.value + " %";
      return target;
    }

    async function render(version, fitDefault = false) {
      if (!active || version !== revision) return;
      try {
        let blob;
        do {
          const target = labels();
          const canvas = document.createElement("canvas");
          canvas.width = target.width;
          canvas.height = target.height;
          const context = canvas.getContext("2d");
          context.fillStyle = "#ffffff";
          context.fillRect(0, 0, target.width, target.height);
          context.drawImage(bitmap, 0, 0, target.width, target.height);
          blob = await new Promise((done, reject) => canvas.toBlob(
            result => result ? done(result) : reject(new Error("Impossible de compresser cette image.")),
            "image/jpeg", Number(quality.value) / 100,
          ));
          if (!active || version !== revision) return;
          if (!fitDefault || blob.size < limit || Number(dimension.value) <= Number(dimension.min)) break;
          dimension.value = Math.max(Number(dimension.min), Math.floor(Number(dimension.value) * 0.8));
        } while (active);
        if (blob.type !== "image/jpeg") throw new Error("Ce navigateur ne permet pas la conversion JPEG.");
        candidate = new File([blob], (file.name.replace(/\.[^.]+$/, "") || "image") + ".jpg", { type: "image/jpeg" });
        const oldUrl = previewUrl;
        previewUrl = URL.createObjectURL(blob);
        image.src = previewUrl;
        if (oldUrl) URL.revokeObjectURL(oldUrl);
        size.textContent = markdownImageSize(blob.size) + " · JPEG";
        size.classList.toggle("has-text-danger", blob.size >= limit);
        size.classList.toggle("has-text-success", blob.size < limit);
        status.textContent = blob.size < limit
          ? "Vérifiez l’aperçu, puis validez. La loupe affiche les pixels à 100 %."
          : "Encore trop volumineuse : réduisez les dimensions ou la qualité pour passer sous 1 Mo.";
        apply.disabled = blob.size >= limit;
        zoom.disabled = false;
      } catch (error) {
        if (active && version === revision) {
          size.textContent = "";
          status.textContent = error.message;
        }
      }
    }

    function scheduleRender() {
      const version = ++revision;
      candidate = null;
      apply.disabled = true;
      size.textContent = "Calcul…";
      status.textContent = "Mise à jour de l’aperçu…";
      labels();
      clearTimeout(timer);
      timer = setTimeout(() => render(version), 120);
    }

    dimension.disabled = quality.disabled = apply.disabled = zoom.disabled = true;
    original.disabled = file.size >= limit;
    quality.value = "82";
    dimensions.textContent = "…";
    qualityLabel.textContent = "82 %";
    size.textContent = "";
    status.textContent = "Lecture de l’image…";
    description.textContent = file.name + " · original : " + markdownImageSize(file.size);
    preview.classList.remove("is-actual-size");
    zoom.setAttribute("aria-pressed", "false");
    zoom.title = "Afficher à 100 % pour vérifier la qualité";
    zoom.setAttribute("aria-label", zoom.title);
    listen(cancel, "click", () => finish(null));
    listen(dialog, "cancel", event => { event.preventDefault(); finish(null); });
    // A previous image's queued close event can arrive after this dialog reopens.
    listen(dialog, "close", () => { if (!dialog.open) finish(null); });
    listen(original, "click", () => { if (file.size < limit) finish(file); });
    listen(apply, "click", () => { if (candidate && candidate.size < limit) finish(candidate); });
    listen(dimension, "input", scheduleRender);
    listen(quality, "input", scheduleRender);
    listen(zoom, "click", () => {
      const actual = preview.classList.toggle("is-actual-size");
      zoom.setAttribute("aria-pressed", String(actual));
      zoom.title = actual ? "Afficher l’image entière" : "Afficher à 100 % pour vérifier la qualité";
      zoom.setAttribute("aria-label", zoom.title);
    });
    dialog.showModal();

    async function initialize() {
      const decoded = await createImageBitmap(file, { imageOrientation: "from-image" });
      if (!active) { decoded.close(); return; }
      bitmap = decoded;
      const edge = Math.max(bitmap.width, bitmap.height);
      dimension.min = Math.min(128, edge);
      dimension.max = Math.min(8192, edge);
      dimension.value = Math.min(1600, edge);
      description.textContent += " · " + bitmap.width + " × " + bitmap.height + " px";
      await render(++revision, true);
      if (active) dimension.disabled = quality.disabled = false;
    }
    initialize().catch(() => {
      if (active) status.textContent = "Impossible de décoder cette image. Choisissez un fichier JPEG, PNG, GIF, WebP ou AVIF lisible.";
    });
  });
}
