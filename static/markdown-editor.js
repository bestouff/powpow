"use strict";

async function markdownRequest(url, options) {
  const response = await fetch(url, options);
  const json = response.headers.get("content-type")?.includes("application/json");
  const data = json ? await response.json() : null;
  if (!response.ok || !data) {
    throw new Error(data?.error || (response.status === 413
      ? "L’image doit faire moins de 1 Mo. Réduisez ses dimensions ou sa qualité."
      : "Impossible de terminer la demande. Vérifiez votre connexion et réessayez."));
  }
  return data;
}

function markdownImage(alt, url) {
  const text = alt.replace(/[\r\n]+/g, " ").replace(/[\\\[\]*_`]/g, "\\$&");
  return "![" + text + "](<" + url + ">)";
}

async function uploadMarkdownImage(prefix, file) {
  const form = new FormData();
  form.append("image", file);
  return markdownRequest(prefix + "/api/markdown/images", { method: "POST", body: form });
}

function initMarkdownEditor(root, prefix) {
  const source = root.querySelector(".md-source");
  const preview = root.querySelector(".md-preview");
  const status = root.querySelector(".md-status");
  const modes = root.querySelectorAll("[data-md-mode]");
  const actions = root.querySelectorAll("[data-md-action]");
  const upload = root.querySelector("[data-md-upload]");
  const files = root.querySelector("[data-md-files]");
  const galleryButton = root.querySelector("[data-md-gallery]");
  const dialog = root.querySelector(".md-gallery");
  const grid = root.querySelector(".md-gallery-grid");
  const galleryStatus = root.querySelector(".md-gallery-status");
  const more = root.querySelector("[data-md-more]");
  let busy = false;
  let mode = "write";
  let previewRequest = null;
  let galleryLoading = false;
  let galleryOffset = 0;
  let gallerySelection = null;
  let dragDepth = 0;
  root.querySelector(".md-controls").hidden = false;

  function message(text, isError = false) {
    status.textContent = text;
    status.classList.toggle("is-danger", isError);
  }

  function updateControls() {
    source.readOnly = busy;
    root.dataset.busy = String(busy);
    actions.forEach(button => { button.disabled = busy || mode === "preview"; });
    modes.forEach(button => {
      button.disabled = busy;
      const active = button.dataset.mdMode === mode;
      button.classList.toggle("is-link", active);
      button.setAttribute("aria-pressed", String(active));
    });
    upload.disabled = galleryButton.disabled = files.disabled = busy;
    grid.querySelectorAll("button").forEach(button => { button.disabled = busy; });
    more.disabled = busy || galleryLoading;
  }

  function writeMode() {
    previewRequest?.abort();
    mode = "write";
    source.hidden = false;
    preview.hidden = true;
    updateControls();
    source.focus();
  }

  async function showPreview() {
    mode = "preview";
    source.hidden = true;
    preview.hidden = false;
    preview.textContent = "Chargement de l’aperçu…";
    preview.setAttribute("aria-busy", "true");
    updateControls();
    previewRequest?.abort();
    const request = new AbortController();
    previewRequest = request;
    try {
      const mailForm = root.closest("form[data-mail-hook]");
      const endpoint = mailForm ? "/api/mails/" + encodeURIComponent(mailForm.dataset.mailHook) + "/preview" : "/api/markdown/preview";
      const payload = { body: source.value };
      if (mailForm) payload.subject = mailForm.elements.subject.value;
      const data = await markdownRequest(prefix + endpoint, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
        signal: request.signal,
      });
      if (request.signal.aborted) return;
      // Only the server's shared, sanitized Markdown renderer supplies HTML.
      preview.innerHTML = data.html;
      if (mailForm) mailForm.querySelector("[data-mail-subject-preview]").textContent = "Objet de l’aperçu : " + data.subject;
      if (!data.html.trim()) preview.textContent = "Aucun contenu à prévisualiser.";
    } catch (error) {
      if (!request.signal.aborted) preview.textContent = error.message;
    } finally {
      if (previewRequest === request) preview.setAttribute("aria-busy", "false");
    }
  }

  function insert(text, start = source.selectionStart, end = source.selectionEnd) {
    writeMode();
    source.setSelectionRange(start, end);
    const readOnly = source.readOnly;
    source.readOnly = false;
    // Native insertion keeps toolbar edits and uploads in the textarea's undo history.
    const inserted = typeof document.execCommand === "function"
      && document.execCommand("insertText", false, text);
    if (!inserted) {
      source.setRangeText(text, start, end, "end");
      source.dispatchEvent(new Event("input", { bubbles: true }));
    }
    source.readOnly = readOnly;
  }

  function format(action) {
    if (busy || mode !== "write") return;
    const start = source.selectionStart;
    const end = source.selectionEnd;
    const selected = source.value.slice(start, end);
    if (action === "bold" || action === "italic") {
      const marker = action === "bold" ? "**" : "*";
      const text = selected || "texte";
      insert(marker + text + marker, start, end);
      source.setSelectionRange(start + marker.length, start + marker.length + text.length);
    } else if (action === "link") {
      const text = selected || "texte du lien";
      insert("[" + text + "](https://)", start, end);
      source.setSelectionRange(start + text.length + 3, start + text.length + 11);
    } else {
      const lineStart = start === 0 ? 0 : source.value.lastIndexOf("\n", start - 1) + 1;
      const nextLine = source.value.indexOf("\n", end);
      const lineEnd = nextLine < 0 ? source.value.length : nextLine;
      const marker = { heading: "## ", list: "- ", quote: "> " }[action];
      const text = source.value.slice(lineStart, lineEnd) || "texte";
      insert(text.split("\n").map(line => marker + line).join("\n"), lineStart, lineEnd);
    }
  }

  function insertImages(images, selection) {
    if (!images.length) return;
    const before = source.value.slice(0, selection.start);
    const after = source.value.slice(selection.end);
    const text = (before && !before.endsWith("\n\n") ? "\n\n" : "")
      + images.join("\n\n") + (after.startsWith("\n\n") ? "" : "\n\n");
    insert(text, selection.start, selection.end);
  }

  async function uploadFiles(list) {
    if (busy || !list.length) return;
    const selection = { start: source.selectionStart, end: source.selectionEnd };
    busy = true;
    updateControls();
    const images = [];
    const errors = [];
    let skipped = 0;
    try {
      for (const [index, file] of Array.from(list).entries()) {
        message("Envoi de l’image " + (index + 1) + "/" + list.length + "…");
        try {
          const prepared = await prepareMarkdownImage(root, file);
          if (!prepared) { skipped++; continue; }
          const image = await uploadMarkdownImage(prefix, prepared);
          images.push(markdownImage(file.name.replace(/\.[^.]+$/, ""), image.url));
        } catch (error) {
          errors.push(file.name + " : " + error.message);
        }
      }
      insertImages(images, selection);
      const result = images.length ? "Images insérées. Enregistrez le contenu pour conserver vos modifications." : "Aucune image insérée.";
      message(errors.length ? errors.join(" ") : result + (skipped ? " " + skipped + " image(s) ignorée(s)." : ""), errors.length > 0);
    } finally {
      busy = false;
      updateControls();
      files.value = "";
    }
  }

  async function choosePhoto(photo) {
    if (busy) return;
    busy = true;
    updateControls();
    galleryStatus.textContent = "Insertion de la photo…";
    try {
      let prepared = null;
      if (photo.size >= Number(root.dataset.imagePromptBytes)) {
        const response = await fetch(photo.url);
        if (!response.ok) throw new Error("Impossible de charger la photo de la galerie.");
        const blob = await response.blob();
        const file = new File([blob], "photo-" + photo.id, { type: blob.type });
        dialog.close();
        prepared = await prepareMarkdownImage(root, file);
        if (!prepared) { message("Photo ignorée."); return; }
        if (prepared === file) prepared = null;
      }
      const image = prepared ? await uploadMarkdownImage(prefix, prepared)
        : await markdownRequest(prefix + "/api/markdown/gallery/" + photo.id, { method: "POST" });
      galleryStatus.textContent = "";
      dialog.close();
      insertImages([markdownImage(photo.caption, image.url)], gallerySelection);
      message("Photo insérée. Enregistrez le contenu pour conserver vos modifications.");
    } catch (error) {
      galleryStatus.textContent = error.message;
      if (!dialog.open) message(error.message, true);
    } finally {
      busy = false;
      updateControls();
    }
  }

  async function loadGallery() {
    if (galleryLoading) return;
    galleryLoading = true;
    updateControls();
    galleryStatus.textContent = "Chargement des photos…";
    try {
      const data = await markdownRequest(prefix + "/api/markdown/gallery?offset=" + galleryOffset);
      for (const photo of data.photos) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "md-gallery-photo";
        const image = document.createElement("img");
        image.src = photo.url;
        image.alt = "";
        image.loading = "lazy";
        const caption = document.createElement("span");
        caption.textContent = photo.caption;
        button.append(image, caption);
        button.addEventListener("click", () => choosePhoto(photo));
        grid.append(button);
      }
      galleryOffset += data.photos.length;
      more.hidden = !data.has_more;
      more.title = "Afficher plus de photos";
      more.setAttribute("aria-label", more.title);
      more.querySelector("i").className = "fa-solid fa-angles-down";
      galleryStatus.textContent = galleryOffset ? "" : "Aucune photo disponible dans la galerie.";
    } catch (error) {
      galleryStatus.textContent = error.message;
      more.hidden = false;
      more.title = "Réessayer";
      more.setAttribute("aria-label", more.title);
      more.querySelector("i").className = "fa-solid fa-rotate-right";
    } finally {
      galleryLoading = false;
      updateControls();
    }
  }

  modes.forEach(button => button.addEventListener("click", () => {
    if (button.dataset.mdMode === "preview") showPreview();
    else writeMode();
  }));
  actions.forEach(button => button.addEventListener("click", () => format(button.dataset.mdAction)));
  upload.addEventListener("click", () => files.click());
  files.addEventListener("change", () => uploadFiles(files.files));
  source.addEventListener("keydown", event => {
    if ((event.ctrlKey || event.metaKey) && !event.altKey && ["b", "i"].includes(event.key.toLowerCase())) {
      event.preventDefault();
      format(event.key.toLowerCase() === "b" ? "bold" : "italic");
    }
  });
  source.addEventListener("paste", event => {
    const images = Array.from(event.clipboardData?.files || []).filter(file => file.type.startsWith("image/"));
    if (images.length) {
      event.preventDefault();
      uploadFiles(images);
    }
  });
  root.addEventListener("dragenter", event => {
    if (Array.from(event.dataTransfer.types).includes("Files")) {
      event.preventDefault();
      dragDepth++;
      root.classList.add("is-dragging");
    }
  });
  root.addEventListener("dragover", event => {
    if (Array.from(event.dataTransfer.types).includes("Files")) {
      event.preventDefault();
      event.dataTransfer.dropEffect = busy ? "none" : "copy";
    }
  });
  root.addEventListener("dragleave", () => {
    dragDepth = Math.max(0, dragDepth - 1);
    if (!dragDepth) root.classList.remove("is-dragging");
  });
  root.addEventListener("drop", event => {
    if (!event.dataTransfer.files.length) return;
    event.preventDefault();
    dragDepth = 0;
    root.classList.remove("is-dragging");
    uploadFiles(event.dataTransfer.files);
  });
  galleryButton.addEventListener("click", () => {
    gallerySelection = { start: source.selectionStart, end: source.selectionEnd };
    dialog.showModal();
    if (!galleryOffset) loadGallery();
  });
  more.addEventListener("click", loadGallery);
  root.querySelector("[data-md-close]").addEventListener("click", () => dialog.close());
  dialog.addEventListener("click", event => { if (event.target === dialog) dialog.close(); });
  source.form?.addEventListener("submit", event => {
    if (busy) {
      event.preventDefault();
      message("Attendez la fin de l’envoi des images avant d’enregistrer.", true);
    }
  });
  updateControls();
}

document.addEventListener("DOMContentLoaded", () => {
  const prefix = document.body.dataset.prefix || "";
  document.querySelectorAll(".markdown-editor").forEach(root => initMarkdownEditor(root, prefix));
});
