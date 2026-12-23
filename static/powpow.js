/* PowPow — extracted JavaScript */
"use strict";

// === Shared utilities ===

function showNotification(message, type) {
  const container = document.getElementById("notification-container");
  if (!container) return;
  const notification = document.createElement("div");
  notification.className = "notification is-" + type + " is-loading";
  notification.innerHTML = '<button class="delete"></button>';
  notification.appendChild(document.createTextNode(message));
  container.appendChild(notification);
  notification.querySelector(".delete").addEventListener("click", function () {
    notification.remove();
  });
  setTimeout(function () {
    notification.remove();
  }, 3000);
}

function updateFileName(input) {
  var fileName = input.files[0]
    ? input.files[0].name
    : "Aucun fichier sélectionné";
  document.getElementById("file-name").textContent = fileName;
}

// === Page initializers ===

document.addEventListener("DOMContentLoaded", function () {
  var prefix = document.body.dataset.prefix || "";

  initNavbar();
  initBadgeCounts(prefix);
  initLoginCheck(prefix);
  initHeroSlideshow(prefix);
  initStaffCarousel(prefix);
  initEquipmentBars();
  initSearchFilter();
  initStaffFilters();
  initPersonDetail(prefix);
  initCalendarSubscription(prefix);
  initCalendarView(prefix);
  initCalendarEditor(prefix);
  scrollCalendarToToday();
  initLoginPage(prefix);
  initQualificationsPage(prefix);
  initValidationPage(prefix);
  initPhotoPage(prefix);
  initManualImport();
  initWebcam(prefix);
  initWebcamExport(prefix);
  initHomeWebcam(prefix);
  initToday();
  initSeasonPasses(prefix);
  initSeasonPassCampaigns(prefix);
});

async function initWebcamExport(prefix) {
  const form = document.getElementById("webcam-export-form");
  if (!form) return;
  document.getElementById("export-date").addEventListener("change", function () {
    if (this.validity.valid) form.requestSubmit(document.getElementById("export-refresh"));
  });
  const selection = document.getElementById("export-selection");
  if (!selection) return;
  const status = document.getElementById("export-selection-status");
  const start = document.getElementById("export-start");
  const end = document.getElementById("export-end");
  const startSlider = document.getElementById("export-range-start");
  const endSlider = document.getElementById("export-range-end");
  const track = selection.querySelector(".webcam-export-range");
  const label = document.getElementById("export-range-label");
  const download = document.getElementById("export-download");
  const thumbnails = new Map();

  async function loadImage(filename) {
    const image = new Image();
    image.src = prefix + "/webcam/images/" + encodeURIComponent(filename);
    await image.decode();
    return image.src;
  }

  function thumbnail(filename) {
    if (!thumbnails.has(filename)) {
      thumbnails.set(filename, loadImage(filename).catch(error => {
        thumbnails.delete(filename);
        throw error;
      }));
    }
    return thumbnails.get(filename);
  }

  function seconds(time) {
    if (!time) return null;
    const [hours, minutes, seconds = 0] = time.split(":").map(Number);
    return hours * 3600 + minutes * 60 + seconds;
  }
  function clock(value) {
    return [Math.floor(value / 3600), Math.floor(value / 60) % 60, value % 60]
      .map(part => String(part).padStart(2, "0")).join(":");
  }

  // Each endpoint owns its request generation, so a slow image cannot replace a newer choice.
  function preview(side) {
    const figure = document.getElementById("export-preview-" + side);
    const photo = figure.querySelector("img");
    const time = figure.querySelector("time");
    const placeholder = figure.querySelector(".webcam-export-placeholder");
    const message = selection.querySelector('[data-preview-status="' + side + '"]');
    let generation = 0;
    let requested = "";
    let displayed = "";
    return async (frame, full) => {
      const filename = frame ? (full ? frame.filename : frame.thumbnail) : "";
      if (filename && filename === requested) return;
      requested = filename;
      const current = ++generation;
      message.textContent = "";
      if (!frame) {
        displayed = "";
        photo.hidden = true;
        placeholder.hidden = false;
        placeholder.textContent = "Aucune image dans cette plage.";
        time.textContent = "";
        time.removeAttribute("datetime");
        return;
      }
      // Hide a previous endpoint until its replacement is decoded.
      if (displayed !== frame.filename && displayed !== frame.thumbnail) {
        photo.hidden = true;
        placeholder.hidden = false;
        placeholder.textContent = "Chargement de l’aperçu…";
        time.textContent = "";
        time.removeAttribute("datetime");
      }
      try {
        const src = await (full ? loadImage(filename) : thumbnail(filename));
        if (current !== generation) return;
        photo.src = src;
        photo.hidden = false;
        placeholder.hidden = true;
        time.textContent = frame.label;
        time.dateTime = frame.received_at;
        displayed = filename;
      } catch (_) {
        if (current !== generation) return;
        requested = "";
        placeholder.textContent = "Aperçu indisponible.";
        message.textContent = "L’image n’a pas pu être chargée. Déplacez la poignée pour réessayer.";
      }
    };
  }

  try {
    const response = await fetch(selection.dataset.list, {cache: "no-cache"});
    if (!response.ok) throw new Error("Cannot load webcam export timeline");
    const list = await response.json();
    if (list.date !== form.elements.date.value || list.camera !== form.elements.camera.value || !list.images.length) {
      throw new Error("Wrong or empty webcam export timeline");
    }
    // The ISO time includes the server's UTC offset. Do not reinterpret it in the browser's timezone.
    const images = list.images.map(frame => ({...frame, seconds: seconds(frame.received_at.slice(11).split(/[Z+-]/)[0])}));
    const firstPreview = preview("start");
    const lastPreview = preview("end");
    const firstSecond = Math.min(86398, Math.floor(images[0].seconds));
    const lastSecond = Math.min(86399, Math.floor(images[images.length - 1].seconds) + 1);

    function update(full) {
      const from = seconds(start.value);
      const to = seconds(end.value);
      startSlider.value = String(from ?? firstSecond);
      endSlider.value = String(to ?? lastSecond);
      startSlider.setAttribute("aria-valuetext", clock(Number(startSlider.value)));
      endSlider.setAttribute("aria-valuetext", clock(Number(endSlider.value)));
      startSlider.setAttribute("aria-valuemax", String(Math.max(0, Number(endSlider.value) - 1)));
      endSlider.setAttribute("aria-valuemin", String(Math.min(86399, Number(startSlider.value) + 1)));
      track.style.setProperty("--export-start", (Number(startSlider.value) / 86399 * 100) + "%");
      track.style.setProperty("--export-end", (Math.max(Number(startSlider.value), Number(endSlider.value)) / 86399 * 100) + "%");
      const ordered = from !== null && to !== null && from < to;
      end.setCustomValidity(from !== null && to !== null && !ordered ? "La fin doit être après le début." : "");
      label.textContent = ordered ? clock(from) + " → " + clock(to) : "Choisissez les heures de début et de fin.";
      const selected = ordered ? images.filter(frame => frame.seconds >= from && frame.seconds < to) : [];
      download.disabled = !selected.length;
      status.textContent = ordered && !selected.length ? "Aucune image dans cette plage. Déplacez les poignées ou modifiez les heures." : "";
      firstPreview(selected[0], full);
      lastPreview(selected[selected.length - 1], full);
    }

    for (const [slider, input, otherSlider, otherInput, isStart] of [
      [startSlider, start, endSlider, end, true],
      [endSlider, end, startSlider, start, false],
    ]) {
      slider.addEventListener("input", () => {
        const other = isStart ? Math.max(1, Number(otherSlider.value)) : Math.min(86398, Number(otherSlider.value));
        const value = isStart ? Math.max(0, Math.min(Number(slider.value), other - 1)) : Math.min(86399, Math.max(Number(slider.value), other + 1));
        input.value = clock(value);
        if (!otherInput.value || other !== Number(otherSlider.value)) otherInput.value = clock(other);
        update(false);
      });
      slider.addEventListener("change", () => update(true));
      input.addEventListener("input", () => update(false));
      input.addEventListener("change", () => update(true));
      slider.disabled = false;
    }
    update(true);
    selection.hidden = false;

    // Warm the whole day, starting near both handles. Previews share in-flight requests.
    const from = seconds(start.value) ?? firstSecond;
    const to = seconds(end.value) ?? lastSecond;
    const distance = frame => Math.min(Math.abs(frame.seconds - from), Math.abs(frame.seconds - to));
    const order = [...images].sort((a, b) => distance(a) - distance(b));
    let next = 0;
    async function preload() {
      while (next < order.length) {
        try { await thumbnail(order[next++].thumbnail); } catch (_) { /* Retry on selection. */ }
      }
    }
    for (let worker = 0; worker < 4; worker++) preload();
  } catch (_) {
    status.textContent = "Les aperçus sont indisponibles. Vous pouvez saisir les heures ci-dessus.";
  }
}

function initToday() {
  if (!document.getElementById("today-page")) return;
  const interval = 5 * 60 * 1000;
  const refreshAt = Date.now() + interval;
  function refresh() {
    if (!document.hidden && Date.now() >= refreshAt) window.location.reload();
  }
  window.setInterval(refresh, interval);
  document.addEventListener("visibilitychange", refresh);
}

function initSeasonPasses(prefix) {
  const container = document.getElementById("season-pass-recipients");
  if (!container) return;
  let saving = 0;
  let editVersion = 0;
  let refreshing = false;
  container.addEventListener("change", async function (event) {
    const checkbox = event.target;
    if (!(checkbox instanceof HTMLInputElement) || !checkbox.matches(".season-pass-print") || checkbox.disabled) return;
    const row = checkbox.closest("tr");
    const previous = !checkbox.checked;
    saving += 1;
    editVersion += 1;
    checkbox.disabled = true;
    try {
      const response = await fetch(prefix + "/api/season-passes/" + row.dataset.passId + "/printed", {
        method: "POST",
        headers: {"Content-Type": "application/json"},
        body: JSON.stringify({printed: checkbox.checked})
      });
      const data = await response.json();
      if (!response.ok) throw new Error(data.error || "Impossible d'enregistrer l'impression.");
      checkbox.checked = data.printed;
      row.classList.toggle("season-pass-printed", data.printed);
      const tbody = row.parentElement;
      Array.from(tbody.rows)
        .sort((a, b) => {
          const printed = Number(a.classList.contains("season-pass-printed")) - Number(b.classList.contains("season-pass-printed"));
          if (printed) return printed;
          if (!a.dataset.purchasedAt) return b.dataset.purchasedAt ? 1 : 0;
          if (!b.dataset.purchasedAt) return -1;
          return Number(a.dataset.purchasedAt) - Number(b.dataset.purchasedAt);
        })
        .forEach(sortedRow => tbody.appendChild(sortedRow));
    } catch (error) {
      checkbox.checked = previous;
      showNotification(error.message, "danger");
    } finally {
      checkbox.disabled = false;
      saving -= 1;
    }
  });

  async function refresh() {
    if (document.hidden || saving || refreshing) return;
    refreshing = true;
    const version = editVersion;
    try {
      const response = await fetch(prefix + "/api/season-passes", {cache: "no-store"});
      if (!response.ok || response.redirected) return;
      const markup = await response.text();
      // Discard a response fetched before a checkbox edit, even if its save has finished.
      if (document.hidden || saving || version !== editVersion) return;
      const template = document.createElement("template");
      template.innerHTML = markup;
      const updated = template.content.querySelector("#season-pass-recipients");
      if (updated && updated.innerHTML !== container.innerHTML) {
        container.innerHTML = updated.innerHTML;
      }
    } catch (_) {
      // Keep the current table and retry on the next refresh.
    } finally {
      refreshing = false;
    }
  }
  window.setInterval(refresh, 3000);
  document.addEventListener("visibilitychange", refresh);
}

function initSeasonPassCampaigns(prefix) {
  document.querySelectorAll("#season-pass-campaigns button").forEach(function (button) {
    button.addEventListener("click", async function () {
      const row = button.closest("tr");
      const deleting = button.classList.contains("campaign-delete");
      const season = row.querySelector(".campaign-season");
      const url = row.querySelector(".campaign-url");
      if (!deleting && (!season.reportValidity() || !url.reportValidity())) return;
      button.disabled = true;
      try {
        const response = await fetch(prefix + "/api/season-pass-campaigns" + (row.dataset.campaignId ? "/" + row.dataset.campaignId : ""), {
          method: deleting ? "DELETE" : "POST",
          headers: {"Content-Type": "application/json"},
          body: deleting ? undefined : JSON.stringify({season: Number(season.value), url: url.value})
        });
        if (!response.ok) {
          const data = await response.json();
          throw new Error(data.error || "Impossible d'enregistrer la campagne.");
        }
        window.location.reload();
      } catch (error) {
        showNotification(error.message, "danger");
        button.disabled = false;
      }
    });
  });
}

function initHomeWebcam(prefix) {
  const preview = document.getElementById("home-webcam");
  if (!preview) return;
  const photo = preview.querySelector("img");
  const placeholder = preview.querySelector(".home-webcam-placeholder");
  let refreshing = false;
  async function refresh() {
    if (document.hidden || refreshing) return;
    refreshing = true;
    try {
      const response = await fetch(prefix + "/api/webcam/latest", {cache: "no-store"});
      if (!response.ok) return;
      const {image} = await response.json();
      if (!image || image.filename === preview.dataset.image) return;
      const next = new Image();
      next.src = prefix + "/webcam/images/" + encodeURIComponent(image.filename + "_small.jpg");
      await next.decode();
      photo.src = next.src;
      photo.classList.remove("is-hidden");
      placeholder.classList.add("is-hidden");
      preview.dataset.image = image.filename;
    } catch (_) {
      // Keep the last preview visible through a temporary network outage.
    } finally {
      refreshing = false;
    }
  }
  window.setInterval(refresh, 60000);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) refresh();
  });
  if (!preview.dataset.image) refresh();
}

function initWebcam(prefix) {
  const page = document.getElementById("webcam-page");
  if (!page) return;
  document.getElementById("webcam-date").addEventListener("change", function () {
    if (this.validity.valid) this.form.requestSubmit();
  });
  initWebcamFullscreen(page);
  let interacting = false;
  let navigating = false;
  const timeline = page.querySelector(".webcam-timeline");
  if (timeline) initTimeline();

  async function initTimeline() {
    const slider = document.getElementById("webcam-slider");
    const output = document.getElementById("webcam-slider-time");
    const status = document.getElementById("webcam-slider-status");
    const photo = page.querySelector(".webcam-photo");
    const time = page.querySelector(".webcam-caption-heading time");
    const weather = page.querySelector(".webcam-weather");
    const original = {src: photo.src, label: time.textContent, date: time.dateTime};
    try {
      const response = await fetch(timeline.dataset.list, {cache: "no-cache"});
      if (!response.ok) throw new Error("Cannot load webcam timeline");
      const {images} = await response.json();
      const selected = images.findIndex(image => image.filename === page.dataset.image);
      if (selected < 0) throw new Error("Selected image missing from timeline");
      slider.max = String(images.length - 1);
      slider.value = String(selected);
      slider.disabled = images.length < 2;
      const thumbnails = new Map();
      let keyboard = false;

      function thumbnail(index) {
        if (!thumbnails.has(index)) {
          thumbnails.set(index, new Promise((resolve, reject) => {
            const image = new Image();
            image.onload = () => resolve(image.src);
            image.onerror = () => {
              thumbnails.delete(index);
              reject(new Error("Cannot load webcam preview"));
            };
            image.src = prefix + "/webcam/images/" + encodeURIComponent(images[index].thumbnail);
          }));
        }
        return thumbnails.get(index);
      }

      function restore() {
        interacting = false;
        slider.value = String(selected);
        photo.src = original.src;
        time.textContent = original.label;
        time.dateTime = original.date;
        output.textContent = original.label;
        slider.setAttribute("aria-valuetext", original.label);
        if (weather) weather.hidden = false;
        status.textContent = "";
      }

      slider.addEventListener("input", async function () {
        interacting = true;
        const index = Number(slider.value);
        const frame = images[index];
        output.textContent = frame.label;
        slider.setAttribute("aria-valuetext", frame.label);
        status.textContent = "";
        try {
          const src = await thumbnail(index);
          // A slow response must not replace a more recent slider selection.
          if (!interacting || navigating || Number(slider.value) !== index) return;
          photo.src = src;
          time.textContent = frame.label;
          time.dateTime = frame.received_at;
          if (weather) weather.hidden = true;
        } catch (_) {
          if (Number(slider.value) === index && !navigating) {
            status.textContent = "Aperçu indisponible. Relâchez pour charger l'image complète.";
          }
        }
      });

      function commit() {
        if (navigating) return;
        const frame = images[Number(slider.value)];
        if (frame.filename === page.dataset.image) {
          restore();
          return;
        }
        navigating = true;
        // Re-render the full image with the weather observation for its timestamp.
        window.location.assign(prefix + "/webcam?image=" + encodeURIComponent(frame.filename));
      }

      slider.addEventListener("pointerdown", () => { interacting = true; });
      slider.addEventListener("pointerup", () => {
        if (Number(slider.value) === selected) restore();
      });
      slider.addEventListener("pointercancel", restore);
      slider.addEventListener("change", () => { if (!keyboard) commit(); });
      const navigationKeys = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"];
      slider.addEventListener("keydown", event => {
        if (navigationKeys.includes(event.key)) {
          keyboard = true;
          interacting = true;
        }
      });
      slider.addEventListener("keyup", event => {
        if (navigationKeys.includes(event.key)) {
          keyboard = false;
          commit();
        }
      });
      slider.addEventListener("blur", () => {
        if (keyboard) {
          keyboard = false;
          commit();
        }
      });

      // Warm the day's small images with bounded concurrency, nearest frames first.
      const order = images.map((_, index) => index)
        .sort((a, b) => Math.abs(a - selected) - Math.abs(b - selected));
      let next = 0;
      async function preload() {
        while (next < order.length && !navigating) {
          try { await thumbnail(order[next++]); } catch (_) { /* Retry on selection. */ }
        }
      }
      for (let worker = 0; worker < 4; worker++) preload();
    } catch (_) {
      status.textContent = "Le curseur est indisponible. Actualisez la page pour réessayer.";
    }
  }

  if (page.dataset.followLatest !== "true") return;
  const view = page.querySelector(".webcam-view");
  let refreshing = false;
  let fullscreenUpdated = false;
  function refreshPaused() {
    return document.hidden || interacting || navigating
      || (document.fullscreenElement && document.fullscreenElement !== view)
      || document.activeElement?.closest(".webcam-history, .webcam-timeline");
  }
  function reload() {
    navigating = true;
    window.location.reload();
  }
  async function refresh() {
    if (refreshing || refreshPaused()) return;
    // Refresh the timeline and history after displaying newer frames in fullscreen.
    if (fullscreenUpdated && document.fullscreenElement !== view) {
      reload();
      return;
    }
    refreshing = true;
    try {
      const camera = page.dataset.camera;
      const query = camera ? "?camera=" + encodeURIComponent(camera) : "";
      const response = await fetch(prefix + "/api/webcam/latest" + query, {cache: "no-store"});
      if (!response.ok) return;
      const data = await response.json();
      if (refreshPaused()) return;
      const imageChanged = data.image && data.image.filename !== page.dataset.image;
      const weatherChanged = data.weather_revision !== page.dataset.weatherRevision;
      if (!imageChanged && !weatherChanged) return;
      if (!view || document.fullscreenElement !== view) {
        reload();
        return;
      }

      const snapshot = await fetch(prefix + "/webcam" + query, {cache: "no-store"});
      if (!snapshot.ok) return;
      const template = document.createElement("template");
      template.innerHTML = await snapshot.text();
      const updated = template.content.querySelector("#webcam-page");
      const photo = updated?.querySelector(".webcam-photo");
      const caption = updated?.querySelector(".webcam-caption");
      if (!photo || !caption) return;
      const next = new Image();
      next.src = photo.src;
      await next.decode();
      if (refreshPaused()) return;
      if (document.fullscreenElement !== view) {
        reload();
        return;
      }

      // Keep the fullscreen element and its button mounted while swapping the frame.
      const currentPhoto = view.querySelector(".webcam-photo");
      currentPhoto.src = next.src;
      currentPhoto.width = next.naturalWidth;
      currentPhoto.height = next.naturalHeight;
      view.querySelector(".webcam-caption").replaceWith(caption);
      page.dataset.image = updated.dataset.image;
      page.dataset.weatherRevision = updated.dataset.weatherRevision;
      fullscreenUpdated = true;
    } catch (_) {
      // Keep the last image visible through a temporary network outage.
    } finally {
      refreshing = false;
      if (fullscreenUpdated && !document.fullscreenElement) refresh();
    }
  }
  window.setInterval(refresh, 60000);
  document.addEventListener("visibilitychange", function () {
    if (!document.hidden) refresh();
  });
  document.addEventListener("fullscreenchange", refresh);
}

function initWebcamFullscreen(page) {
  const view = page.querySelector(".webcam-view");
  const button = page.querySelector(".webcam-fullscreen");
  if (!button || !document.fullscreenEnabled) return;
  button.classList.remove("is-hidden");
  button.addEventListener("click", async () => {
    try {
      if (document.fullscreenElement === view) await document.exitFullscreen();
      else await view.requestFullscreen();
    } catch (_) {
      showNotification("Le plein écran est indisponible.", "warning");
    }
  });
  document.addEventListener("fullscreenchange", () => {
    const fullscreen = document.fullscreenElement === view;
    const label = fullscreen ? "Quitter le plein écran" : "Plein écran";
    button.title = label;
    button.setAttribute("aria-label", label);
    button.querySelector(".webcam-fullscreen-label").textContent = label;
    const icon = button.querySelector("i");
    icon.classList.toggle("fa-expand", !fullscreen);
    icon.classList.toggle("fa-compress", fullscreen);
  });
}

function initCalendarSubscription(prefix) {
  const box = document.getElementById("calendar-subscription");
  if (!box) return;
  const url = document.getElementById("calendar-subscription-url");
  const links = document.getElementById("calendar-subscription-links");
  const create = document.getElementById("calendar-create-link");
  const regenerate = document.getElementById("calendar-regenerate-link");
  const message = document.getElementById("calendar-subscription-message");
  const endpoint = prefix + "/api/person/" + box.dataset.staffId + "/calendar-subscription";

  async function load(options) {
    create.disabled = true;
    regenerate.disabled = true;
    message.textContent = "";
    try {
      const response = await fetch(endpoint, options);
      if (!response.ok) throw new Error("Impossible de charger l'abonnement au calendrier.");
      const data = await response.json();
      const subscription = data.subscription;
      links.classList.toggle("d-none", !subscription);
      create.classList.toggle("d-none", !!subscription);
      regenerate.classList.toggle("d-none", !subscription);
      url.value = subscription ? subscription.url : "";
      if (subscription) document.getElementById("calendar-subscribe-link").href = subscription.webcal_url;
      if (options) message.textContent = "Lien prêt. Utilisez « S'abonner au calendrier » ou copiez l'URL dans votre agenda.";
    } catch (error) {
      message.textContent = error.message;
    } finally {
      create.disabled = false;
      regenerate.disabled = false;
    }
  }

  function save(regenerate) {
    return load({method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify({regenerate})});
  }
  create.addEventListener("click", function () { save(false); });
  regenerate.addEventListener("click", function () { save(true); });
  document.getElementById("calendar-copy-link").addEventListener("click", async function () {
    try {
      await navigator.clipboard.writeText(url.value);
      message.textContent = "URL copiée.";
    } catch (_) {
      url.focus();
      url.select();
      message.textContent = "Copiez l'adresse sélectionnée.";
    }
  });
  load();
}

function initStaffFilters() {
  const table = document.getElementById("staff-list-table");
  if (!table) return;
  const buttons = Array.from(table.querySelectorAll(".staff-filter"));
  const rows = Array.from(table.querySelectorAll("tbody tr"));
  const active = new Set();
  const reset = document.getElementById("staff-filter-reset");

  function update() {
    let count = 0;
    rows.forEach(function (row) {
      const matches = Array.from(active).every(function (filter) {
        if (filter === "membership") return row.dataset.currentMember === "true";
        if (filter === "admin") return row.dataset.isAdmin === "true";
        if (filter === "qualifications") return row.dataset.hasQualifications === "true";
        return row.dataset.poles.split(",").includes(filter.slice("pole:".length));
      });
      row.hidden = !matches;
      if (matches) count += 1;
    });
    buttons.forEach(function (button) {
      button.setAttribute("aria-pressed", String(active.has(button.dataset.filter)));
    });
    document.getElementById("staff-filter-count").textContent = count + " personnes affichées sur " + rows.length;
    document.getElementById("staff-filter-empty").classList.toggle("d-none", count !== 0);
    reset.classList.toggle("d-none", active.size === 0);
  }

  buttons.forEach(function (button) {
    button.addEventListener("click", function () {
      const filter = button.dataset.filter;
      if (active.has(filter)) active.delete(filter);
      else active.add(filter);
      update();
    });
  });
  reset.addEventListener("click", function () {
    active.clear();
    update();
  });
}

function initManualImport() {
  const data = document.getElementById("manual-import-data");
  if (!data) return;
  const config = JSON.parse(data.dataset.config);
  const search = document.getElementById("manual-import-search");
  const clearSearch = document.getElementById("manual-import-clear");
  const results = document.getElementById("manual-import-results");
  const modal = document.getElementById("manual-import-modal");
  const form = document.getElementById("manual-import-form");
  const confirm = document.getElementById("manual-import-confirm");
  const error = document.getElementById("manual-import-error");
  const duplicate = document.getElementById("manual-import-duplicate");
  const allowDuplicate = document.getElementById("manual-import-allow-duplicate");
  let selected = null;
  let requestNumber = 0;
  let timer;

  function text(tag, value, className) {
    const element = document.createElement(tag);
    element.textContent = value;
    if (className) element.className = className;
    return element;
  }
  function showError(element, message) {
    element.textContent = message;
    element.classList.toggle("is-hidden", !message);
  }
  function currentFields() {
    return Object.fromEntries(new FormData(form).entries());
  }
  function historyLabel(entry) {
    const date = entry.date ? new Date(entry.date).toLocaleDateString("fr-FR", { timeZone: "Europe/Paris" }) : "Date inconnue";
    return date + " — saison " + entry.season + " — " + entry.method;
  }
  function historyList(entries, clickable) {
    const list = text("ul", "", "is-size-7");
    if (!entries.length) list.append(text("li", "Aucune adhésion précédente.", "has-text-grey"));
    for (const entry of entries) {
      const item = text("li", "", "mb-2");
      item.append(text("span", historyLabel(entry) + " : "));
      const name = (entry.identity.first_name + " " + entry.identity.last_name).trim();
      function value(label, action, field) {
        if (!clickable || !label) return text("span", label || "—");
        const button = text("button", label, "button is-small is-text p-0");
        button.type = "button";
        button.dataset.copyField = field;
        button.title = "Reprendre cette valeur dans le formulaire";
        button.addEventListener("click", () => { action(); identityWarning(); });
        return button;
      }
      item.append(value(name, () => {
        form.elements.namedItem("first_name").value = entry.identity.first_name;
        form.elements.namedItem("last_name").value = entry.identity.last_name;
      }, "name"));
      item.append(text("span", " · "));
      item.append(value(entry.identity.email, () => { form.elements.namedItem("email").value = entry.identity.email; }, "email"));
      item.append(text("span", " · "));
      item.append(value(entry.identity.phone, () => { form.elements.namedItem("phone").value = entry.identity.phone; }, "phone"));
      list.append(item);
    }
    return list;
  }
  function identityWarning() {
    const warning = document.getElementById("manual-import-identity-warning");
    const values = currentFields();
    const normalize = value => (value || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
    const differs = selected && (normalize(values.first_name) !== normalize(config.defaults.first_name) || normalize(values.last_name) !== normalize(config.defaults.last_name));
    warning.textContent = differs ? "Le nom du staff choisi diffère du bénéficiaire indiqué. Vérifiez qu'il s'agit bien de la bonne personne avant de confirmer." : "";
    warning.classList.toggle("is-hidden", !differs);
  }
  function open(staff) {
    selected = staff;
    const fields = staff ? staff.fields : config.defaults;
    for (const name of ["first_name", "last_name", "email", "phone", "comment"]) {
      form.elements.namedItem(name).value = fields[name] || "";
    }
    document.getElementById("manual-import-modal-title").textContent = staff ? "Ajouter l'adhésion à ce staff" : "Créer un nouvel adhérent";
    document.getElementById("manual-import-selection").textContent = staff ? "Staff sélectionné : " + staff.fields.first_name + " " + staff.fields.last_name + " (" + staff.id + ")" : "Création d'une nouvelle fiche staff";
    showError(error, "");
    allowDuplicate.checked = false;
    duplicate.classList.toggle("is-hidden", !(staff && staff.paid_for_season));
    allowDuplicate.required = !!(staff && staff.paid_for_season);
    document.getElementById("manual-import-history-section").classList.toggle("is-hidden", !staff);
    document.getElementById("manual-import-history").replaceChildren(historyList(staff ? staff.history : [], true));
    identityWarning();
    modal.classList.add("is-active");
    form.elements.namedItem("first_name").focus();
  }
  async function loadResults() {
    const number = ++requestNumber;
    const searchError = document.getElementById("manual-import-search-error");
    showError(searchError, "");
    const params = new URLSearchParams({ source: config.source, id: config.id, q: search.value });
    try {
      const response = await fetch(config.search_url + "?" + params);
      const body = await response.json().catch(() => ({}));
      if (number !== requestNumber) return;
      if (!response.ok || response.redirected || !Array.isArray(body)) throw new Error(body.error || "Impossible de charger les résultats.");
      results.replaceChildren();
      if (!body.length) results.append(text("p", "Aucun résultat. Essayez un autre nom, email ou numéro de téléphone.", "has-text-grey"));
      for (const staff of body) {
        const card = text("div", "", "box");
        const heading = text("a", staff.fields.first_name + " " + staff.fields.last_name, "has-text-weight-bold");
        heading.href = config.profile_prefix + staff.id;
        heading.target = "_blank";
        heading.rel = "noopener noreferrer";
        card.append(heading);
        card.append(text("p", "Email : " + (staff.fields.email || "—")));
        card.append(text("p", "Téléphone : " + (staff.fields.phone || "—")));
        const date = staff.last_membership_date ? new Date(staff.last_membership_date).toLocaleDateString("fr-FR", { timeZone: "Europe/Paris" }) : "Aucune";
        card.append(text("p", "Dernière adhésion : " + date + (staff.latest_season ? " — saison " + staff.latest_season : "")));
        if (staff.historical_name) card.append(text("p", "Ancienne adhésion : " + staff.historical_name, "help"));
        card.append(text("p", "Adhésions précédentes :", "has-text-weight-semibold mt-2 is-size-7"));
        card.append(historyList(staff.history, false));
        if (staff.paid_for_season) card.append(text("p", "Déjà adhérent pour la saison " + config.season, "has-text-warning-dark"));
        const button = text("button", "C'est bien lui/elle", "button is-link mt-3");
        button.type = "button";
        button.addEventListener("click", () => open(staff));
        card.append(button);
        results.append(card);
      }
    } catch (failure) {
      if (number === requestNumber) {
        results.replaceChildren();
        showError(searchError, failure.message);
      }
    }
  }
  search.addEventListener("input", () => {
    clearSearch.disabled = !search.value;
    ++requestNumber;
    clearTimeout(timer);
    timer = setTimeout(loadResults, 250);
  });
  clearSearch.addEventListener("click", () => {
    clearTimeout(timer);
    search.value = "";
    clearSearch.disabled = true;
    search.focus();
    loadResults();
  });
  document.getElementById("manual-import-new").addEventListener("click", () => open(null));
  modal.querySelectorAll("[data-close-import]").forEach(button => button.addEventListener("click", () => { if (!confirm.disabled) modal.classList.remove("is-active"); }));
  document.addEventListener("keydown", event => { if (event.key === "Escape" && !confirm.disabled) modal.classList.remove("is-active"); });
  form.addEventListener("input", identityWarning);
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (!form.reportValidity()) return;
    confirm.disabled = true;
    confirm.classList.add("is-loading");
    showError(error, "");
    try {
      const response = await fetch(config.submit_url, {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ action: selected ? "update" : "create", staff_id: selected ? selected.id : null, expected_updated_at: selected ? selected.updated_at : null, fields: currentFields(), allow_duplicate: allowDuplicate.checked }),
      });
      const body = await response.json().catch(() => ({}));
      if (!response.ok || response.redirected || !body.success) {
        if (body.code === "duplicate_membership") { duplicate.classList.remove("is-hidden"); allowDuplicate.required = true; }
        if (body.code === "stale_staff") loadResults();
        throw new Error(body.error || "Impossible d'importer cette adhésion. Vérifiez vos droits et les champs saisis.");
      }
      window.location.assign(config.back_url);
    } catch (failure) { showError(error, failure.message); }
    finally { confirm.disabled = false; confirm.classList.remove("is-loading"); }
  });
  loadResults();
}

// --- Block 1: Navbar burger toggle ---
function initNavbar() {
  var burger = document.querySelector(".navbar-burger");
  if (!burger) return;
  var menu = document.getElementById(burger.dataset.target);
  if (!menu) return;
  burger.addEventListener("click", function () {
    burger.classList.toggle("is-active");
    menu.classList.toggle("is-active");
    burger.setAttribute("aria-expanded", String(menu.classList.contains("is-active")));
  });
}

// --- Block: Hero slideshow ---
function initHeroSlideshow(prefix) {
  var container = document.querySelector(".hero-slides");
  if (!container) return;

  var photos;
  try {
    photos = JSON.parse(container.dataset.photos || "[]");
  } catch (e) {
    photos = [];
  }
  if (photos.length === 0) {
    // No photos — show a plain gradient background
    container.style.background =
      "linear-gradient(135deg, #2d395c 0%, #4a6fa5 100%)";
    return;
  }

  var pfx = container.dataset.prefix || "";

  // Shuffle so each page load shows a different sequence (Fisher-Yates)
  for (var i = photos.length - 1; i > 0; i--) {
    var j = Math.floor(Math.random() * (i + 1));
    var tmp = photos[i];
    photos[i] = photos[j];
    photos[j] = tmp;
  }

  // Create slide elements
  photos.forEach(function (photo, i) {
    var slide = document.createElement("div");
    slide.className = "hero-slide" + (i === 0 ? " is-active" : "");
    slide.style.backgroundImage = "url(" + pfx + "/photos/" + photo.id + ")";
    container.appendChild(slide);
  });

  // Create a single credit overlay above the hero overlay
  var credit = document.createElement("span");
  credit.className = "photo-credit hero-credit";
  credit.textContent = photos[0].name ? "\u00A9 " + photos[0].name : "";
  container.parentElement.appendChild(credit);

  if (photos.length <= 1) return;

  // Rotate slides
  var current = 0;
  var slides = container.querySelectorAll(".hero-slide");
  setInterval(function () {
    slides[current].classList.remove("is-active");
    current = (current + 1) % slides.length;
    slides[current].classList.add("is-active");
    credit.textContent = photos[current].name
      ? "\u00A9 " + photos[current].name
      : "";
  }, 5000);

  // Parallax effect: move slides at half scroll speed
  var hero = document.getElementById("hero");
  if (hero) {
    window.addEventListener(
      "scroll",
      function () {
        var scrollY = window.scrollY;
        if (scrollY < hero.offsetHeight) {
          var offset = Math.round(scrollY * 0.4);
          slides.forEach(function (s) {
            s.style.transform = "translateY(" + offset + "px)";
          });
        }
      },
      { passive: true },
    );
  }
}

// --- Block: Equipment progress bar scroll animation ---
function initEquipmentBars() {
  var bars = document.querySelectorAll(".equip-bar-fill[data-progress]");
  if (bars.length === 0) return;

  if ("IntersectionObserver" in window) {
    var observer = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (entry) {
          if (entry.isIntersecting) {
            var bar = entry.target;
            bar.style.width = bar.dataset.progress + "%";
            observer.unobserve(bar);
          }
        });
      },
      { threshold: 0.2 },
    );

    bars.forEach(function (bar) {
      observer.observe(bar);
    });
  } else {
    // Fallback: animate immediately
    bars.forEach(function (bar) {
      bar.style.width = bar.dataset.progress + "%";
    });
  }
}

// --- Block: Fullscreen image modal ---
(function () {
  var modal = document.getElementById("img-modal");
  if (!modal) return;
  var modalImg = modal.querySelector(".img-modal-content");

  document.querySelectorAll(".img-modal-trigger").forEach(function (trigger) {
    trigger.addEventListener("click", function (e) {
      e.preventDefault();
      modalImg.src = trigger.dataset.src || trigger.querySelector("img").src;
      modal.classList.add("is-active");
    });
  });

  modal.addEventListener("click", function () {
    modal.classList.remove("is-active");
  });

  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && modal.classList.contains("is-active")) {
      modal.classList.remove("is-active");
    }
  });
})();

// --- Block: Contact email modal ---
(function () {
  var modal = document.getElementById("contact-modal");
  if (!modal) return;
  var openBtn = document.getElementById("open-contact-modal");
  var closeBtn = document.getElementById("close-contact-modal");
  var cancelBtn = document.getElementById("cancel-contact-modal");
  var submitBtn = document.getElementById("contact-submit");
  var form = document.getElementById("contact-form");
  var nameInput = document.getElementById("contact-name");
  var emailInput = document.getElementById("contact-email");
  var prefilled = false;

  function openModal() {
    modal.classList.add("is-active");
    if (!prefilled) {
      prefilled = true;
      var prefix = document.body.dataset.prefix || "";
      fetch(prefix + "/api/me")
        .then(function (r) {
          if (!r.ok) throw new Error();
          return r.json();
        })
        .then(function (d) {
          if (d.first_name || d.last_name) {
            nameInput.value = (
              (d.first_name || "") +
              " " +
              (d.last_name || "")
            ).trim();
          }
          if (d.email) emailInput.value = d.email;
        })
        .catch(function () {
          /* not logged in, leave fields empty */
        });
    }
  }

  function closeModal() {
    modal.classList.remove("is-active");
  }

  if (openBtn)
    openBtn.addEventListener("click", function (e) {
      e.preventDefault();
      openModal();
    });
  if (closeBtn) closeBtn.addEventListener("click", closeModal);
  if (cancelBtn) cancelBtn.addEventListener("click", closeModal);
  modal
    .querySelector(".modal-background")
    .addEventListener("click", closeModal);
  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && modal.classList.contains("is-active"))
      closeModal();
  });

  if (submitBtn)
    submitBtn.addEventListener("click", function () {
      if (!form.reportValidity()) return;
      submitBtn.classList.add("is-loading");
      var prefix = document.body.dataset.prefix || "";
      fetch(prefix + "/contact", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          name: nameInput.value,
          email: emailInput.value,
          subject: document.getElementById("contact-subject").value,
          message: document.getElementById("contact-message").value,
        }),
      })
        .then(function (r) {
          return r.json().then(function (d) {
            return { ok: r.ok, data: d };
          });
        })
        .then(function (res) {
          submitBtn.classList.remove("is-loading");
          if (res.ok) {
            showNotification("Message envoyé !", "success");
            form.reset();
            closeModal();
          } else {
            showNotification(res.data.error || "Erreur", "danger");
          }
        })
        .catch(function () {
          submitBtn.classList.remove("is-loading");
          showNotification("Erreur réseau", "danger");
        });
    });
})();

// --- Block 2: Badge counts ---
function initBadgeCounts(prefix) {
  fetch(prefix + "/api/badge-counts")
    .then(function (r) {
      return r.json();
    })
    .then(function (d) {
      document.querySelectorAll(".nav-badge").forEach(function (b) {
        var c = d[b.dataset.badge];
        if (c > 0) {
          b.textContent = c;
          b.classList.remove("d-none");
        }
      });
    })
    .catch(function () {});
}

// --- Block 3: Login check / me API ---
function initLoginCheck(prefix) {
  fetch(prefix + "/api/me")
    .then(function (r) {
      if (r.status === 401) initVolunteerTutorial(prefix);
      if (r.ok) return r.json();
      throw 0;
    })
    .then(function (d) {
      var b = document.getElementById("login-btn");
      if (b) {
        b.innerHTML = '<i class="fa-solid fa-user"></i>&nbsp;';
        b.appendChild(document.createTextNode(d.first_name + " " + d.last_name));
        b.href = d.membership_only ? prefix + "/admin" : prefix + "/person/" + d.id;
        var lo = document.createElement("a");
        lo.className = "navbar-item";
        lo.href = prefix + "/logout";
        lo.innerHTML = '<i class="fa-solid fa-right-from-bracket"></i>';
        b.parentNode.insertBefore(lo, b.nextSibling);
      }
      if (d.is_admin || d.is_chief) {
        document.querySelectorAll(".navbar-admin").forEach(function (el) {
          el.style.display = "";
        });
      }
      if (!d.membership_only) {
        document.querySelectorAll(".navbar-staff").forEach(function (el) {
          el.style.display = "";
        });
        initVolunteerTutorial(prefix, d);
      }
    })
    .catch(function () {});
}

// --- Block: Equipment cycle (3-state: closed → partial → open → closed) ---
function cycleEquipment(el) {
  var id = el.dataset.id;
  var prefix = el.dataset.prefix;
  var statusMap = {
    open: { cls: "is-success", label: "Ouvert" },
    closed: { cls: "is-danger", label: "Fermé" },
    partial: { cls: "is-warning", label: "Partiel" },
  };
  el.disabled = true;
  fetch(prefix + "/api/equipment/" + id, {
    method: "POST",
  })
    .then(function (r) {
      if (!r.ok) throw new Error("Erreur " + r.status);
      return r.json();
    })
    .then(function (d) {
      var info = statusMap[d.status] || statusMap.closed;
      el.className = "button is-small equip-cycle-btn " + info.cls;
      el.textContent = info.label;
      el.dataset.status = d.status;
      var section = el.closest("#today-page section.box");
      if (section) {
        var buttons = section.querySelectorAll(".equip-cycle-btn");
        var open = section.querySelectorAll('.equip-cycle-btn[data-status="open"]').length;
        var partial = section.querySelectorAll('.equip-cycle-btn[data-status="partial"]').length;
        var count = section.querySelector(".today-equipment-count");
        count.textContent = open + " / " + buttons.length + " " + count.dataset.opened +
          (partial > 0 ? " · " + partial + " " + count.dataset.partial : "");
      }
    })
    .catch(function (err) {
      alert("Erreur: " + err.message);
    })
    .finally(function () {
      el.disabled = false;
    });
}

// --- Block 4: Search filter enter key ---
function initSearchFilter() {
  var searchInput = document.getElementById("searchInput");
  if (!searchInput) return;
  searchInput.addEventListener("keypress", function (e) {
    if (e.key === "Enter") {
      document.getElementById("filterForm").submit();
    }
  });
}

// --- Blocks 7-10: Person detail ---
function initPersonDetail(prefix) {
  var personDataEl = document.getElementById("person-data");
  var staffId = personDataEl ? personDataEl.dataset.staffId : null;
  if (!staffId) return;

  // Block 7: Pôle checkbox handler
  document.querySelectorAll(".pole-checkbox").forEach(function (checkbox) {
    checkbox.addEventListener("change", async function () {
      var poleId = this.dataset.poleId;
      var checked = this.checked;

      // Confirm unsubscription from a pôle
      if (!checked) {
        if (!confirm("Se désinscrire de ce pôle ?")) {
          this.checked = true;
          return;
        }
      }

      try {
        var response = await fetch(
          prefix + "/api/person/" + staffId + "/role",
          {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ pole_id: poleId, add: checked }),
          },
        );

        if (!response.ok) {
          var error = await response.text();
          throw new Error(error);
        }

        showNotification(
          checked ? "Pôle ajouté" : "Pôle retiré",
          "success",
        );
        setTimeout(function () {
          location.reload();
        }, 500);
      } catch (error) {
        console.error("Error:", error);
        showNotification("Erreur: " + error.message, "danger");
        this.checked = !checked;
      }
    });
  });

  // Block 8: Admin controls (validated, chief, admin/god, comment)
  var validatedCheckboxes = document.querySelectorAll(
    ".role-validated-checkbox",
  );
  validatedCheckboxes.forEach(function (checkbox) {
    checkbox.addEventListener("change", async function () {
      var poleId = this.dataset.poleId;
      var checked = this.checked;

      if (!confirm(checked ? "Valider ce bénévole pour ce pôle ?" : "Retirer la validation de ce bénévole pour ce pôle ?")) {
        this.checked = !checked;
        return;
      }

      try {
        var response = await fetch(
          prefix + "/api/person/" + staffId + "/role",
          {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ pole_id: poleId, validated: checked }),
          },
        );

        if (!response.ok) {
          var error = await response.text();
          throw new Error(error);
        }

        showNotification(
          checked ? "Rôle validé" : "Validation retirée",
          "success",
        );
      } catch (error) {
        console.error("Error:", error);
        showNotification("Erreur: " + error.message, "danger");
        this.checked = !checked;
      }
    });
  });

  document
    .querySelectorAll(".role-chief-checkbox")
    .forEach(function (checkbox) {
      checkbox.addEventListener("change", async function () {
        var poleId = this.dataset.poleId;
        var checked = this.checked;
        var validatedCheckbox = document.querySelector(
          '.role-validated-checkbox[data-pole-id="' + poleId + '"]',
        );

        // Confirm removal of the chief status
        if (!checked) {
          if (!confirm("Retirer le statut de chef de ce pôle ?")) {
            this.checked = true;
            return;
          }
        }

        try {
          var response = await fetch(
            prefix + "/api/person/" + staffId + "/role",
            {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({ pole_id: poleId, chief: checked }),
            },
          );

if (!response.ok) {
          var error = await response.text();
          try {
            error = JSON.parse(error).error || error;
          } catch (e) {}
          throw new Error(error);
        }

          if (validatedCheckbox) {
            if (checked) {
              validatedCheckbox.checked = true;
              validatedCheckbox.disabled = true;
            } else {
              validatedCheckbox.disabled = false;
            }
          }

          showNotification(
            checked ? "Défini comme chef" : "Chef retiré",
            "success",
          );
        } catch (error) {
          console.error("Error:", error);
          showNotification("Erreur: " + error.message, "danger");
          this.checked = !checked;
        }
      });
    });

  var adminCb = document.getElementById("admin-cb");
  var godCb = document.getElementById("god-cb");

  if (adminCb) {
    adminCb.addEventListener("change", async function () {
      if (!this.checked && godCb) {
        godCb.checked = false;
      }
      try {
        var response = await fetch(prefix + "/api/admin/flags", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            staff_id: staffId,
            is_admin: adminCb.checked,
            is_god: godCb ? godCb.checked : false,
          }),
        });
        var data = await response.json();
        if (data.success) {
          adminCb.checked = data.is_admin;
          if (godCb) godCb.checked = data.is_god;
          showNotification("Droits mis à jour", "success");
        } else {
          showNotification("Erreur: " + (data.error || "Inconnue"), "danger");
          location.reload();
        }
      } catch (error) {
        showNotification("Erreur réseau: " + error.message, "danger");
        location.reload();
      }
    });
  }

  if (godCb) {
    godCb.addEventListener("change", async function () {
      if (this.checked && adminCb) {
        adminCb.checked = true;
      }
      try {
        var response = await fetch(prefix + "/api/admin/flags", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            staff_id: staffId,
            is_admin: adminCb ? adminCb.checked : false,
            is_god: godCb.checked,
          }),
        });
        var data = await response.json();
        if (data.success) {
          if (adminCb) adminCb.checked = data.is_admin;
          godCb.checked = data.is_god;
          showNotification("Droits mis à jour", "success");
        } else {
          showNotification("Erreur: " + (data.error || "Inconnue"), "danger");
          location.reload();
        }
      } catch (error) {
        showNotification("Erreur réseau: " + error.message, "danger");
        location.reload();
      }
    });
  }

  var optoutImportCb = document.getElementById("optout-import-cb");
  var optoutWeeklyCb = document.getElementById("optout-weekly-cb");

  var saveEmailPrefs = async function () {
    try {
      var response = await fetch(prefix + "/api/my/email-preferences", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          no_import_emails: optoutImportCb ? optoutImportCb.checked : false,
          no_weekly_emails: optoutWeeklyCb ? optoutWeeklyCb.checked : false,
        }),
      });
      var data = await response.json();
      if (data.success) {
        if (optoutImportCb) optoutImportCb.checked = data.no_import_emails;
        if (optoutWeeklyCb) optoutWeeklyCb.checked = data.no_weekly_emails;
        showNotification("Préférences de mail enregistrées", "success");
      } else {
        showNotification("Erreur: " + (data.error || "Inconnue"), "danger");
        location.reload();
      }
    } catch (error) {
      showNotification("Erreur réseau: " + error.message, "danger");
      location.reload();
    }
  };

  if (optoutImportCb) {
    optoutImportCb.addEventListener("change", saveEmailPrefs);
  }
  if (optoutWeeklyCb) {
    optoutWeeklyCb.addEventListener("change", saveEmailPrefs);
  }

  var saveCommentBtn = document.getElementById("save-comment-btn");
  if (saveCommentBtn) {
    saveCommentBtn.addEventListener("click", async function () {
      var comment = document.getElementById("comment-input").value;
      var btn = this;
      btn.classList.add("is-loading");

      try {
        var response = await fetch(
          prefix + "/api/person/" + staffId + "/comment",
          {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ comment: comment }),
          },
        );

        if (!response.ok) {
          var error = await response.text();
          throw new Error(error);
        }

        showNotification("Commentaire enregistré", "success");
      } catch (error) {
        console.error("Error:", error);
        showNotification("Erreur: " + error.message, "danger");
      } finally {
        btn.classList.remove("is-loading");
      }
    });
  }

  // Block 9: Contact edit
  var saveContactBtn = document.getElementById("save-contact-btn");
  if (saveContactBtn) {
    saveContactBtn.addEventListener("click", async function () {
      if (!confirm("Attention à bien vérifier avant de confirmer !")) return;
      var email = document.getElementById("edit-email").value;
      var phone = document.getElementById("edit-phone").value;
      var btn = this;
      btn.classList.add("is-loading");

      try {
        var response = await fetch(
          prefix + "/api/person/" + staffId + "/contact",
          {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ email: email, phone: phone || null }),
          },
        );

        if (!response.ok) {
          var error = await response.text();
          try {
            error = JSON.parse(error).error || error;
          } catch (e) {}
          throw new Error(error);
        }

        var result = await response.json();
        if (result.email_pending) {
          document.getElementById("edit-email").value = result.current_email;
          var message = document.getElementById("contact-message");
          message.textContent = result.message;
          message.classList.remove("d-none");
          return;
        }
        location.reload();
      } catch (error) {
        console.error("Error:", error);
        showNotification("Erreur: " + error.message, "danger");
      } finally {
        btn.classList.remove("is-loading");
      }
    });
  }

  // Block 10: Calendar presence toggle (personal)
  initPersonalCalendar(prefix);
}

function updatePersonalStaffing(cell, presence) {
  var quantity = Number(cell.dataset.quantity);
  var minimal = Number(cell.dataset.minimalQuantity);
  cell.querySelectorAll(".pcal-presence-cb").forEach(function (cb) {
    cb.checked = presence[cb.dataset.half + "_half"];
  });
  cell.classList.toggle("pcal-active", presence.first_half || presence.second_half);
  cell.querySelectorAll(".pcal-shift").forEach(function (shift) {
    shift.title = presence[shift.dataset.half + "_title"];
    var filled = presence["filled_" + shift.dataset.half];
    var complete = filled >= quantity;
    var sufficient = filled >= minimal;
    shift.classList.toggle("cal-complete", complete);
    shift.classList.toggle("cal-warning", sufficient && !complete);
    shift.classList.toggle("cal-danger", !sufficient);
    var count = shift.querySelector(".pcal-count");
    count.querySelector(".cal-count-filled").textContent = filled;
    count.classList.toggle("has-text-success", complete);
    count.classList.toggle("has-text-warning-dark", sufficient && !complete);
    count.classList.toggle("has-text-danger", !sufficient);
  });
}

function initPersonalCalendar(prefix) {
  document.querySelectorAll(".pcal-presence-cb").forEach(function (cb) {
    cb.addEventListener("change", async function () {
      var needId = this.dataset.need;
      var staffIdVal = this.dataset.staff;
      var half = this.dataset.half;
      var value = this.checked;

      if (document.getElementById('person-data').dataset.confirmChanges === 'true' &&
          !confirm(value ? 'Ajouter cette présence au planning de ce bénévole ?' : 'Retirer cette présence du planning de ce bénévole ?')) {
        this.checked = !value;
        return;
      }

      var cell = this.closest("td");
      var controls = cell.querySelectorAll(".pcal-presence-cb");
      controls.forEach(function (control) { control.disabled = true; });
      try {
        var response = await fetch(prefix + "/api/calendar/toggle", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            needs_id: needId,
            staff_id: staffIdVal,
            half: half,
            value: value,
          }),
        });

        if (!response.ok) {
          var body = await response.json().catch(function () {
            return {};
          });
          throw new Error(body.error || "Erreur serveur");
        }

        updatePersonalStaffing(cell, await response.json());
      } catch (error) {
        console.error("Error:", error);
        showNotification("Erreur: " + error.message, "danger");
        this.checked = !value;
      } finally {
        controls.forEach(function (control) { control.disabled = false; });
      }
    });
  });
}

// --- Block 12: Calendar view presence toggle ---
function initCalendarView(prefix) {
  var presenceCbs = document.querySelectorAll(".presence-cb");
  if (presenceCbs.length === 0) return;

  presenceCbs.forEach(function (cb) {
    cb.addEventListener("change", async function () {
      var needId = this.dataset.need;
      var staffId = this.dataset.staff;
      var half = this.dataset.half;
      var value = this.checked;

      if (this.dataset.confirmChanges === 'true' &&
          !confirm(value ? 'Ajouter cette présence au planning de ce bénévole ?' : 'Retirer cette présence du planning de ce bénévole ?')) {
        this.checked = !value;
        return;
      }

      try {
        var response = await fetch(prefix + "/api/calendar/toggle", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            needs_id: needId,
            staff_id: staffId,
            half: half,
            value: value,
          }),
        });

        if (!response.ok) {
          if (response.status === 403) {
            throw new Error(
              "Vous ne pouvez modifier que votre disponibilité ou celle du staff de vos pôles",
            );
          }
          var body = await response.json().catch(function () {
            return {};
          });
          throw new Error(body.error || "Erreur serveur");
        }

        var cell = this.closest("td");
        var anyChecked = Array.from(cell.querySelectorAll(".presence-cb")).some(
          function (c) {
            return c.checked;
          },
        );
        cell.classList.toggle("cal-active", anyChecked);

        var colIndex = cell.cellIndex;
        var table = this.closest("table");
        var th = table.querySelector(
          "thead tr th:nth-child(" + (colIndex + 1) + ")",
        );
        if (th) {
          var filledFirst = 0,
            filledSecond = 0;
          table.querySelectorAll("tbody tr").forEach(function (row) {
            var c = row.cells[colIndex];
            if (c) {
              var cbs = c.querySelectorAll(".presence-cb");
              cbs.forEach(function (cb) {
                if (cb.checked && cb.dataset.half === "first") filledFirst++;
                if (cb.checked && cb.dataset.half === "second") filledSecond++;
              });
            }
          });
          var countEl = th.querySelector(".cal-day-count");
          if (countEl) {
            var spans = countEl.children;
            if (spans.length === 2) {
              var qty = Number(th.dataset.quantity);
              var minimal = Number(th.dataset.minimalQuantity);
              spans[0].querySelector(".cal-count-filled").textContent = filledFirst;
              spans[1].querySelector(".cal-count-filled").textContent = filledSecond;
              function countClass(filled) {
                if (filled >= qty) return "has-text-success";
                return filled >= minimal ? "has-text-warning-dark" : "has-text-danger";
              }
              spans[0].className = countClass(filledFirst);
              spans[1].className = countClass(filledSecond);
              var isComplete = filledFirst >= qty && filledSecond >= qty;
              var isMinimal = filledFirst >= minimal && filledSecond >= minimal;
              function updateColumnClass(element) {
                element.classList.toggle("cal-complete", isComplete);
                element.classList.toggle("cal-warning", isMinimal && !isComplete);
                element.classList.toggle("cal-danger", !isMinimal);
              }
              updateColumnClass(th);
              table.querySelectorAll("tbody tr").forEach(function (row) {
                var c = row.cells[colIndex];
                if (c) updateColumnClass(c);
              });
            }
          }
        }
      } catch (error) {
        console.error("Error:", error);
        showNotification("Erreur: " + error.message, "danger");
        this.checked = !value;
      }
    });
  });
}

// --- Block 13: Calendar editor ---
function linkStaffingInputs(comfortable, minimal) {
  comfortable.addEventListener("input", function () {
    comfortable.setCustomValidity("");
    var quantity = comfortable.valueAsNumber;
    if (
      !Number.isInteger(quantity) ||
      quantity < 0 ||
      comfortable.validity.rangeOverflow
    ) return;
    if (minimal.valueAsNumber === 0 || minimal.valueAsNumber > quantity) {
      minimal.value = comfortable.value;
    }
  });
  minimal.addEventListener("input", function () {
    comfortable.setCustomValidity("");
    if (!minimal.validity.valid) return;
    if (minimal.valueAsNumber > comfortable.valueAsNumber) {
      comfortable.value = minimal.value;
    }
  });
}

function validateStaffingInputs(comfortable, minimal) {
  comfortable.setCustomValidity("");
  if (!comfortable.reportValidity() || !minimal.reportValidity()) return false;
  if (Number(comfortable.value) < Number(minimal.value)) {
    comfortable.setCustomValidity("Le besoin confortable doit être supérieur ou égal au besoin minimal.");
    comfortable.reportValidity();
    return false;
  }
  return true;
}

function initCalendarEditor(prefix) {
  var dayModal = document.getElementById("day-modal");
  if (!dayModal) return;

  var polesEl = document.getElementById("poles-data");
  var editableEl = document.getElementById("editable-data");
  if (!polesEl || !editableEl) return;

  var poles = JSON.parse(polesEl.textContent);
  var editablePoles = new Set(JSON.parse(editableEl.textContent));

  function formatDateTitle(dayStr) {
    var parts = dayStr.split("-");
    var dt = new Date(parts[0], parts[1] - 1, parts[2]);
    var dayNames = [
      "Dimanche",
      "Lundi",
      "Mardi",
      "Mercredi",
      "Jeudi",
      "Vendredi",
      "Samedi",
    ];
    var monthNames = [
      "janvier",
      "février",
      "mars",
      "avril",
      "mai",
      "juin",
      "juillet",
      "août",
      "septembre",
      "octobre",
      "novembre",
      "décembre",
    ];
    return (
      dayNames[dt.getDay()] +
      " " +
      dt.getDate() +
      " " +
      monthNames[dt.getMonth()] +
      " " +
      dt.getFullYear()
    );
  }

  function renderCardsInto(container, targetDay, dayNeedsMap) {
    container.innerHTML = "";
    for (var i = 0; i < poles.length; i++) {
      var pole = poles[i];
      var existing = dayNeedsMap[pole.id] || null;
      var hasNeed = !!existing;
      var qty = existing ? existing.quantity : 0;
      var minimal = existing ? existing.minimal_quantity : 0;
      var nightly = existing ? existing.nightly : pole.default_nightly;

      var canEdit = editablePoles.has(pole.id);
      var card = document.createElement("div");
      card.className = "pole-card" + (hasNeed ? " has-need" : "");
      card.dataset.poleId = pole.id;

      if (canEdit) {
        card.innerHTML =
          '<div class="card-title"></div>' +
          '<div class="field"><label class="label is-small">Besoin minimal</label>' +
          '<div class="control"><input aria-label="Besoin minimal" class="input is-small card-minimal" type="number" min="0" max="32767" step="1" required value="' +
          minimal + '"></div></div>' +
          '<div class="field"><label class="label is-small">Besoin confortable</label>' +
          '<div class="control"><input aria-label="Besoin confortable" class="input is-small card-qty" type="number" min="1" max="32767" step="1" required value="' +
          qty +
          '"></div></div>' +
          '<div class="field"><div class="nightly-switch">' +
          '<span class="side-label' +
          (nightly ? "" : " is-active") +
          '" data-role="day"><i class="fa-solid fa-sun"></i> Journée</span>' +
          '<label class="switch"><input type="checkbox" class="nightly-cb"' +
          (nightly ? " checked" : "") +
          '><span class="check"></span></label>' +
          '<span class="side-label' +
          (nightly ? " is-active" : "") +
          '" data-role="night"><i class="fa-solid fa-moon"></i> Nocturne</span>' +
          "</div></div>" +
          '<div class="card-actions">' +
          '<button class="button is-primary is-small btn-card-save"><span class="icon is-small"><i class="fa-solid fa-floppy-disk"></i></span><span>' +
          (hasNeed ? "Modifier" : "Créer") +
          "</span></button>" +
          (hasNeed
            ? '<button class="button is-danger is-small is-outlined btn-card-delete"><span class="icon is-small"><i class="fa-solid fa-trash"></i></span><span>Supprimer</span></button>'
            : "") +
          "</div>";
      } else {
        card.innerHTML =
          '<div class="card-title"></div>' +
          '<div class="field"><label class="label is-small">Besoin minimal</label>' +
          '<div class="control"><input class="input is-small card-minimal" type="number" value="' +
          minimal + '" disabled></div></div>' +
          '<div class="field"><label class="label is-small">Besoin confortable</label>' +
          '<div class="control"><input class="input is-small card-qty" type="number" min="0" value="' +
          qty +
          '" disabled></div></div>' +
          '<div class="field"><div class="nightly-switch">' +
          '<span class="side-label' +
          (nightly ? "" : " is-active") +
          '"><i class="fa-solid fa-sun"></i> Journée</span>' +
          '<label class="switch"><input type="checkbox" class="nightly-cb"' +
          (nightly ? " checked" : "") +
          ' disabled><span class="check"></span></label>' +
          '<span class="side-label' +
          (nightly ? " is-active" : "") +
          '"><i class="fa-solid fa-moon"></i> Nocturne</span>' +
          "</div></div>";
      }

      card.querySelector(".card-title").textContent = pole.name;
      if (canEdit) {
        (function (card, pole, targetDay) {
          var comfortable = card.querySelector(".card-qty");
          var minimal = card.querySelector(".card-minimal");
          linkStaffingInputs(comfortable, minimal);
          var cb = card.querySelector(".nightly-cb");
          var lblDay = card.querySelector('[data-role="day"]');
          var lblNight = card.querySelector('[data-role="night"]');
          function syncLabels() {
            lblDay.classList.toggle("is-active", !cb.checked);
            lblNight.classList.toggle("is-active", cb.checked);
          }
          cb.addEventListener("change", syncLabels);
          lblDay.addEventListener("click", function () {
            cb.checked = false;
            syncLabels();
          });
          lblNight.addEventListener("click", function () {
            cb.checked = true;
            syncLabels();
          });

          card
            .querySelector(".btn-card-save")
            .addEventListener("click", async function () {
              if (!validateStaffingInputs(comfortable, minimal)) return;
              var q = Number(comfortable.value);
              var n = cb.checked;
              try {
                var resp = await fetch(prefix + "/api/calendar/needs", {
                  method: "POST",
                  headers: { "Content-Type": "application/json" },
                  body: JSON.stringify({
                    pole_id: pole.id,
                    day: targetDay,
                    quantity: q,
                    minimal_quantity: Number(minimal.value),
                    nightly: n,
                  }),
                });
                if (!resp.ok) throw new Error(await resp.text());
                showNotification(pole.name + " enregistré", "success");
                location.reload();
              } catch (err) {
                showNotification("Erreur: " + err.message, "danger");
              }
            });

          var delBtn = card.querySelector(".btn-card-delete");
          if (delBtn) {
            delBtn.addEventListener("click", async function () {
              if (
                !confirm(
                  "Supprimer le besoin pour " +
                    pole.name +
                    "\u00a0? Les présences associées seront aussi supprimées.",
                )
              )
                return;
              try {
                var resp = await fetch(prefix + "/api/calendar/needs", {
                  method: "DELETE",
                  headers: { "Content-Type": "application/json" },
                  body: JSON.stringify({
                    pole_id: pole.id,
                    day: targetDay,
                  }),
                });
                if (!resp.ok) throw new Error(await resp.text());
                showNotification(pole.name + " supprimé", "success");
                location.reload();
              } catch (err) {
                showNotification("Erreur: " + err.message, "danger");
              }
            });
          }
        })(card, pole, targetDay);
      }

      container.appendChild(card);
    }
  }

  // ========== 1. Table cell click -> day-editor modal ==========
  document.querySelectorAll(".cal-table td.day-cell").forEach(function (cell) {
    cell.addEventListener("click", function () {
      var day = cell.dataset.day;
      document.getElementById("day-modal-title").textContent =
        formatDateTitle(day);
      dayModal.classList.add("is-active");
      fetch(prefix + "/api/calendar/needs-by-day?day=" + day)
        .then(function (r) {
          if (!r.ok) throw new Error();
          return r.json();
        })
        .then(function (needs) {
          var map = {};
          for (var i = 0; i < needs.length; i++)
            map[needs[i].pole] = needs[i];
          renderCardsInto(
            document.getElementById("day-pole-cards"),
            day,
            map,
          );
        })
        .catch(function () {
          showNotification("Erreur chargement", "danger");
        });
    });
  });
  document
    .getElementById("close-day-modal")
    .addEventListener("click", function () {
      dayModal.classList.remove("is-active");
    });
  dayModal
    .querySelector(".modal-background")
    .addEventListener("click", function () {
      dayModal.classList.remove("is-active");
    });

  // ========== 2. "Ajouter" button -> calendar-picker modal ==========
  var addModal = document.getElementById("add-modal");
  var calendarInitialised = false;
  var needDaysSet = new Set();
  var addSelectedDay = null;

  var openAddModal = document.getElementById("open-add-modal");
  if (openAddModal) {
    openAddModal.addEventListener("click", function () {
      addModal.classList.add("is-active");
      if (!calendarInitialised) {
        calendarInitialised = true;
        requestAnimationFrame(function () {
          initCalendar();
        });
      } else {
        fetchNeedDays();
      }
    });
  }
  document
    .getElementById("close-add-modal")
    .addEventListener("click", function () {
      addModal.classList.remove("is-active");
    });
  addModal
    .querySelector(".modal-background")
    .addEventListener("click", function () {
      addModal.classList.remove("is-active");
    });

  function initCalendar() {
    var calendars = bulmaCalendar.attach("#calendar-widget", {
      displayMode: "inline",
      type: "date",
      lang: "fr",
      weekStart: 1,
      dateFormat: "YYYY-MM-DD",
      showHeader: false,
      showFooter: false,
    });
    if (calendars.length > 0) {
      calendars[0].on("select", function (e) {
        var dt = e.data.date.start;
        if (dt) {
          var y = dt.getFullYear();
          var m = String(dt.getMonth() + 1).padStart(2, "0");
          var d = String(dt.getDate()).padStart(2, "0");
          addSelectedDay = y + "-" + m + "-" + d;
          fetchAddDayNeeds();
        }
      });
    }

    var calContainer =
      addModal.querySelector(".datetimepicker") ||
      document.querySelector("#calendar-widget").parentElement;
    if (calContainer) {
      var observer = new MutationObserver(function () {
        highlightDates();
      });
      observer.observe(calContainer, { childList: true, subtree: true });
    }

    fetchNeedDays();
  }

  function fetchAddDayNeeds() {
    document.getElementById("add-no-selection").style.display = "none";
    document.getElementById("add-edit-panel").classList.remove("d-none");
    document.getElementById("add-panel-title").textContent =
      formatDateTitle(addSelectedDay);
    fetch(prefix + "/api/calendar/needs-by-day?day=" + addSelectedDay)
      .then(function (r) {
        if (!r.ok) throw new Error();
        return r.json();
      })
      .then(function (needs) {
        var map = {};
        for (var i = 0; i < needs.length; i++) map[needs[i].pole] = needs[i];
        renderCardsInto(
          document.getElementById("add-pole-cards"),
          addSelectedDay,
          map,
        );
      })
      .catch(function () {
        showNotification("Erreur chargement", "danger");
      });
  }

  function fetchNeedDays() {
    fetch(prefix + "/api/calendar/need-days")
      .then(function (r) {
        if (!r.ok) throw new Error();
        return r.json();
      })
      .then(function (days) {
        needDaysSet = new Set(days);
        highlightDates();
      })
      .catch(function (err) {
        console.error("Error fetching need days:", err);
      });
  }

  function highlightDates() {
    addModal.querySelectorAll(".date-item.has-need").forEach(function (el) {
      el.classList.remove("has-need");
    });
    var monthEl = addModal.querySelector(".datepicker-nav-month");
    var yearEl = addModal.querySelector(".datepicker-nav-year");
    if (!monthEl || !yearEl) return;
    var frMonths = {
      janvier: 0,
      février: 1,
      fevrier: 1,
      mars: 2,
      avril: 3,
      mai: 4,
      juin: 5,
      juillet: 6,
      août: 7,
      aout: 7,
      septembre: 8,
      octobre: 9,
      novembre: 10,
      décembre: 11,
      decembre: 11,
    };
    var month = frMonths[monthEl.textContent.trim().toLowerCase()];
    var year = parseInt(yearEl.textContent.trim());
    if (month === undefined || isNaN(year)) return;
    addModal
      .querySelectorAll(".datepicker-body .datepicker-date")
      .forEach(function (dc) {
        if (
          dc.classList.contains("is-disabled") ||
          !dc.classList.contains("is-current-month")
        )
          return;
        var btn = dc.querySelector(".date-item");
        if (!btn) return;
        var dayNum = parseInt(btn.textContent);
        if (!dayNum || isNaN(dayNum)) return;
        var dateKey =
          year +
          "-" +
          String(month + 1).padStart(2, "0") +
          "-" +
          String(dayNum).padStart(2, "0");
        if (needDaysSet.has(dateKey)) btn.classList.add("has-need");
      });
  }

  // ========== 3. Opening day modal ==========
  document.querySelectorAll("#opening-day-needs .pole-card").forEach(function (card) {
    linkStaffingInputs(
      card.querySelector(".opening-qty"),
      card.querySelector(".opening-minimal"),
    );
  });
  var openingDayModal = document.getElementById("opening-day-modal");
  var openingDayBtn = document.getElementById("open-add-opening-day-modal");
  var openingDayConfirm = document.getElementById("opening-day-confirm");
  var openingDayConfirmText = document.getElementById(
    "opening-day-confirm-text",
  );
  var openingDaySubmit = document.getElementById("opening-day-submit");
  var closeOpeningDayModal = document.getElementById("close-opening-day-modal");
  var openingCalendarInit = false;
  var openingSelectedDay = null;
  var openingSelectedEndDay = null;
  var openingCalendar = null;

  if (openingDayBtn) {
    openingDayBtn.addEventListener("click", function () {
      openingDayModal.classList.add("is-active");
      openingSelectedDay = null;
      openingSelectedEndDay = null;
      if (openingCalendar) openingCalendar.clear();
      if (openingDayConfirm) openingDayConfirm.style.display = "none";
      if (!openingCalendarInit) {
        openingCalendarInit = true;
        requestAnimationFrame(function () {
          initOpeningCalendar();
        });
      }
    });
  }

  function initOpeningCalendar() {
    var cals = bulmaCalendar.attach("#opening-day-picker", {
      displayMode: "inline",
      type: "date",
      isRange: true,
      allowSameDayRange: true,
      lang: "fr",
      weekStart: 1,
      dateFormat: "YYYY-MM-DD",
      showHeader: false,
      showFooter: false,
    });
    if (cals.length > 0) {
      openingCalendar = cals[0];
      openingCalendar.on("select:start", function (e) {
        updateOpeningSelection(e.data.date.start, e.data.date.start);
      });
      openingCalendar.on("select", function (e) {
        updateOpeningSelection(e.data.date.start, e.data.date.end);
      });
    }
  }

  function updateOpeningSelection(start, end) {
    if (!start || !end) return;
    function dateKey(dt) {
      return (
        dt.getFullYear() + "-" +
        String(dt.getMonth() + 1).padStart(2, "0") + "-" +
        String(dt.getDate()).padStart(2, "0")
      );
    }
    openingSelectedDay = dateKey(start);
    openingSelectedEndDay = dateKey(end);
    openingDayConfirmText.textContent =
      openingSelectedDay === openingSelectedEndDay
        ? "Jour d'ouverture le " + formatDateTitle(openingSelectedDay) + " ?"
        : "Jours d'ouverture du " + formatDateTitle(openingSelectedDay) +
          " au " + formatDateTitle(openingSelectedEndDay) + " inclus ?";
    openingDayConfirm.style.display = "block";
  }

  if (openingDaySubmit) {
    openingDaySubmit.addEventListener("click", function () {
      if (!openingSelectedDay) return;
      var needs = [];
      var cards = document.querySelectorAll("#opening-day-needs .pole-card");
      for (var i = 0; i < cards.length; i++) {
        var quantityInput = cards[i].querySelector(".opening-qty");
        var minimalInput = cards[i].querySelector(".opening-minimal");
        if (!validateStaffingInputs(quantityInput, minimalInput)) return;
        needs.push({
          pole_id: cards[i].dataset.poleId,
          quantity: Number(quantityInput.value),
          minimal_quantity: Number(minimalInput.value),
          nightly: cards[i].querySelector(".opening-nightly").checked,
        });
      }
      if (!needs.some(function (need) { return need.quantity > 0; })) {
        showNotification("Indiquez un besoin pour au moins un rôle", "warning");
        return;
      }
      openingDaySubmit.classList.add("is-loading");
      fetch(prefix + "/api/calendar/opening-day", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          day: openingSelectedDay,
          end_day: openingSelectedEndDay,
          needs: needs,
        }),
      })
        .then(function (resp) {
          if (!resp.ok)
            return resp.json().then(function (d) {
              throw new Error(d.error || "Erreur");
            });
          return resp.json();
        })
        .then(function (data) {
          showNotification(
            data.days_created + " jour(s) d'ouverture créé(s) (" +
              data.needs_created + " besoins). Les jours existants sont conservés.",
            "success",
          );
          setTimeout(function () {
            location.reload();
          }, 800);
        })
        .catch(function (err) {
          showNotification(err.message, "danger");
          openingDaySubmit.classList.remove("is-loading");
        });
    });
  }

  if (closeOpeningDayModal) {
    closeOpeningDayModal.addEventListener("click", function () {
      openingDayModal.classList.remove("is-active");
    });
  }
  if (openingDayModal) {
    openingDayModal
      .querySelector(".modal-background")
      .addEventListener("click", function () {
        openingDayModal.classList.remove("is-active");
      });
  }

  // ========== 4. Go / NoGo modal ==========
  var gonogoModal = document.getElementById("gonogo-modal");
  var gonogoTitle = document.getElementById("gonogo-title");
  var closeGonogoModal = document.getElementById("close-gonogo-modal");
  var gonogoCancel = document.getElementById("gonogo-cancel");
  var gonogoGo = document.getElementById("gonogo-go");
  var gonogoNogo = document.getElementById("gonogo-nogo");
  var gonogoDay = "";

  document.querySelectorAll(".opening-tag").forEach(function (tag) {
    tag.addEventListener("click", function () {
      gonogoDay = tag.dataset.day;
      gonogoTitle.textContent = formatDateTitle(gonogoDay);
      gonogoModal.classList.add("is-active");
    });
  });

  function closeGonogo() {
    gonogoModal.classList.remove("is-active");
    gonogoDay = "";
  }

  if (closeGonogoModal) closeGonogoModal.addEventListener("click", closeGonogo);
  if (gonogoCancel) gonogoCancel.addEventListener("click", closeGonogo);
  if (gonogoModal) {
    gonogoModal
      .querySelector(".modal-background")
      .addEventListener("click", closeGonogo);
  }

  function sendGonogoStatus(status) {
    if (!gonogoDay) return;
    var btn = status === "validated" ? gonogoGo : gonogoNogo;
    btn.classList.add("is-loading");
    fetch(prefix + "/api/calendar/opening-day/status", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ day: gonogoDay, status: status }),
    })
      .then(function (resp) {
        if (!resp.ok)
          return resp.json().then(function (d) {
            throw new Error(d.error || "Erreur");
          });
        return resp.json();
      })
      .then(function () {
        var label = status === "validated" ? "Confirmé" : "Annulé";
        showNotification(
          label + " : " + formatDateTitle(gonogoDay),
          status === "validated" ? "success" : "warning",
        );
        setTimeout(function () {
          location.reload();
        }, 800);
      })
      .catch(function (err) {
        showNotification(err.message, "danger");
        btn.classList.remove("is-loading");
      });
  }

  if (gonogoGo)
    gonogoGo.addEventListener("click", function () {
      sendGonogoStatus("validated");
    });
  if (gonogoNogo)
    gonogoNogo.addEventListener("click", function () {
      sendGonogoStatus("canceled");
    });
}

// --- Block 14: Login page ---
function createStaffSearch(prefix) {
  var retryAt = 0;
  var sharedLimit = false;
  function cooldownError() {
    var seconds = Math.max(1, Math.ceil((retryAt - Date.now()) / 1000));
    var unit = seconds >= 86400 ? [86400, "jour"] : seconds >= 3600 ? [3600, "heure"] : seconds >= 60 ? [60, "minute"] : [1, "seconde"];
    var count = Math.ceil(seconds / unit[0]);
    var wait = count + " " + unit[1] + (count > 1 ? "s" : "");
    var message = sharedLimit
      ? "La recherche est temporairement très sollicitée."
      : "Trop de recherches de noms. Pour respecter la vie privée des bénévoles, merci de ne pas multiplier les recherches pour parcourir ou collecter leurs noms. Insister pendant le blocage peut le prolonger jusqu’à une semaine.";
    var error = new Error(message + " Réessayez dans " + wait + ".");
    error.rateLimited = true;
    return error;
  }
  return async function (q) {
    if (Date.now() < retryAt) throw cooldownError();
    var response = await fetch(prefix + "/api/staff/search?q=" + encodeURIComponent(q));
    if (response.status === 429) {
      var seconds = Number(response.headers.get("Retry-After"));
      if (!Number.isFinite(seconds) || seconds <= 0) seconds = 60;
      var data = await response.json().catch(function () { return {}; });
      var until = Date.now() + seconds * 1000;
      if (until >= retryAt) {
        retryAt = until;
        sharedLimit = data.reason === "shared";
      }
      throw cooldownError();
    }
    if (!response.ok) throw new Error("Erreur de recherche. Réessayez plus tard.");
    return response.json();
  };
}

function showStaffSearchError(panel, error) {
  var message = document.createElement("p");
  message.className = error.rateLimited ? "notification is-warning is-light mb-0" : "panel-block";
  message.setAttribute("role", "alert");
  message.textContent = error.message || "Erreur de recherche";
  panel.replaceChildren(message);
  panel.style.display = "block";
}

function initLoginPage(prefix) {
  var input = document.getElementById("search-input");
  if (!input) return;

  var panel = document.getElementById("results-panel");
  var confirmBox = document.getElementById("confirm-box");
  var confirmText = document.getElementById("confirm-text");
  var sendBtn = document.getElementById("send-btn");
  var successBox = document.getElementById("success-box");
  var errorBox = document.getElementById("error-box");
  var errorText = document.getElementById("error-text");
  var debounceTimer = null;
  var selectedStaff = null;
  var searchNumber = 0;
  var searchStaff = createStaffSearch(prefix);

  input.addEventListener("input", function () {
    clearTimeout(debounceTimer);
    confirmBox.style.display = "none";
    successBox.style.display = "none";
    errorBox.style.display = "none";
    selectedStaff = null;
    var currentSearch = ++searchNumber;
    panel.style.display = "none";
    panel.innerHTML = "";
    document.dispatchEvent(new Event("powpow:login-search"));
    var q = input.value.trim();
    if (q.length < 4) {
      return;
    }
    debounceTimer = setTimeout(function () {
      searchStaff(q)
        .then(function (data) {
          if (currentSearch !== searchNumber) return;
          panel.innerHTML = "";
          if (data.length === 0) {
            panel.innerHTML = '<p class="panel-block">Aucun résultat</p>';
          } else {
            data.forEach(function (s) {
              var a = document.createElement("a");
              a.className = "panel-block";
              a.textContent = s.first_name + " " + s.last_name;
              a.href = "#";
              a.addEventListener("click", function (e) {
                e.preventDefault();
                selectedStaff = s;
                confirmText.textContent =
                  "Envoyer un email de connexion à " +
                  s.first_name +
                  " " +
                  s.last_name +
                  " ?";
                confirmBox.style.display = "block";
                successBox.style.display = "none";
                errorBox.style.display = "none";
                document.dispatchEvent(new Event("powpow:login-selected"));
              });
              panel.appendChild(a);
            });
          }
          panel.style.display = "block";
          document.dispatchEvent(new Event("powpow:login-results"));
        })
        .catch(function (error) {
          if (currentSearch !== searchNumber) return;
          showStaffSearchError(panel, error);
          document.dispatchEvent(new Event("powpow:login-results"));
        });
    }, 300);
  });

  sendBtn.addEventListener("click", function () {
    if (!selectedStaff || sendBtn.disabled) return;
    var requestedSearch = searchNumber;
    sendBtn.disabled = true;
    sendBtn.classList.add("is-loading");
    errorBox.style.display = "none";
    fetch(prefix + "/api/login/send", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ staff_id: selectedStaff.id }),
    })
      .then(function (r) {
        return r.json().then(function (data) { return {ok: r.ok, data: data}; });
      })
      .then(function (response) {
        if (requestedSearch !== searchNumber) return;
        if (response.ok && response.data.success) {
          confirmBox.style.display = "none";
          panel.style.display = "none";
          successBox.style.display = "block";
          input.value = "";
          selectedStaff = null;
          document.dispatchEvent(new Event("powpow:login-sent"));
        } else {
          errorText.textContent = response.data.error || "Erreur inconnue";
          errorBox.style.display = "block";
        }
      })
      .catch(function () {
        if (requestedSearch !== searchNumber) return;
        errorText.textContent = "Erreur réseau";
        errorBox.style.display = "block";
      })
      .finally(function () {
        sendBtn.disabled = false;
        sendBtn.classList.remove("is-loading");
      });
  });
}

// --- Block 14b: Qualifications page staff search ---
function initQualificationsPage(prefix) {
  var input = document.getElementById("sq-staff-search");
  if (!input) return;

  var panel = document.getElementById("sq-staff-results");
  var hiddenInput = document.getElementById("sq-staff-id");
  var selectedBox = document.getElementById("sq-staff-selected");
  var selectedName = document.getElementById("sq-staff-selected-name");
  var debounceTimer = null;
  var searchStaff = createStaffSearch(prefix);

  input.addEventListener("input", function () {
    clearTimeout(debounceTimer);
    hiddenInput.value = "";
    selectedBox.style.display = "none";
    var q = input.value.trim();
    if (q.length < 4) {
      panel.style.display = "none";
      panel.innerHTML = "";
      return;
    }
    debounceTimer = setTimeout(function () {
      searchStaff(q)
        .then(function (data) {
          panel.innerHTML = "";
          if (data.length === 0) {
            panel.innerHTML = '<p class="panel-block">Aucun résultat</p>';
          } else {
            data.forEach(function (s) {
              var a = document.createElement("a");
              a.className = "panel-block";
              a.textContent = s.first_name + " " + s.last_name;
              a.href = "#";
              a.addEventListener("click", function (e) {
                e.preventDefault();
                hiddenInput.value = s.id;
                selectedName.textContent = s.first_name + " " + s.last_name;
                selectedBox.style.display = "block";
                panel.style.display = "none";
                input.value = s.first_name + " " + s.last_name;
              });
              panel.appendChild(a);
            });
          }
          panel.style.display = "block";
        })
        .catch(function (error) { showStaffSearchError(panel, error); });
    }, 300);
  });
}

// --- Block 15: Validation page ---
function initValidationPage(prefix) {
  // doValidate is called from onclick attributes in the HTML
  if (!document.querySelector('[onclick*="doValidate"]')) return;
  // Make doValidate global since it's called from inline onclick
  // (already defined below as a global function)
}

async function doValidate(staffId, poleId, accept) {
  var prefix = document.body.dataset.prefix || "";
  var row = document.getElementById("row-" + staffId + "-" + poleId);
  if (!row) return;
  try {
    if (accept) {
      var r = await fetch(prefix + "/api/person/" + staffId + "/role", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ pole_id: poleId, validated: true }),
      });
      if (!r.ok) throw new Error("Erreur validation");
    } else {
      var r2 = await fetch(prefix + "/api/person/" + staffId + "/role", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ pole_id: poleId, add: false }),
      });
      if (!r2.ok) throw new Error("Erreur suppression");
    }
    row.remove();
    var tbody = document.querySelector("tbody");
    if (tbody && tbody.children.length === 0) {
      tbody.innerHTML =
        '<tr><td colspan="3" class="has-text-centered has-text-grey-light py-5">Aucune demande en attente de validation</td></tr>';
    }
  } catch (e) {
    alert(e.message || "Erreur");
  }
}

// --- Block 16: Photo page ---
function initPhotoPage(prefix) {
  var searchInput = document.getElementById("photographer-search");
  if (!searchInput) return;

  // File input name display
  document.querySelectorAll('input[type="file"]').forEach(function (input) {
    input.addEventListener("change", function (e) {
      var fileName = e.target.files[0]
        ? e.target.files[0].name
        : "Aucun fichier sélectionné";
      var fileNameSpan = e.target.closest(".file").querySelector(".file-name");
      if (fileNameSpan) fileNameSpan.textContent = fileName;
    });
  });

  var resultsPanel = document.getElementById("photographer-results");
  var hiddenInput = document.getElementById("photographer_id");
  var selectedBox = document.getElementById("photographer-selected");
  var selectedTag = document.getElementById("photographer-selected-tag");
  var clearBtn = document.getElementById("photographer-clear");
  var createBox = document.getElementById("create-staff-box");
  var createBtn = document.getElementById("create-staff-btn");
  var createError = document.getElementById("create-staff-error");
  var uploadBtn = document.getElementById("upload-btn");
  var debounceTimer = null;
  var searchStaff = createStaffSearch(prefix);

  function selectStaff(id, name) {
    hiddenInput.value = id;
    selectedTag.textContent = name;
    selectedBox.style.display = "block";
    searchInput.style.display = "none";
    resultsPanel.style.display = "none";
    createBox.style.display = "none";
    uploadBtn.disabled = false;
  }

  if (clearBtn)
    clearBtn.addEventListener("click", function () {
      hiddenInput.value = "";
      selectedBox.style.display = "none";
      searchInput.style.display = "";
      searchInput.value = "";
      searchInput.focus();
      uploadBtn.disabled = true;
    });

  searchInput.addEventListener("input", function () {
    clearTimeout(debounceTimer);
    resultsPanel.style.display = "none";
    resultsPanel.innerHTML = "";
    createBox.style.display = "none";
    var q = searchInput.value.trim();
    if (q.length < 4) return;

    debounceTimer = setTimeout(function () {
      searchStaff(q)
        .then(function (data) {
          resultsPanel.innerHTML = "";
          if (data.length === 0) {
            resultsPanel.innerHTML =
              '<p class="panel-block">Aucun résultat</p>';
          } else {
            data.forEach(function (s) {
              var a = document.createElement("a");
              a.className = "panel-block";
              a.textContent = s.first_name + " " + s.last_name;
              a.href = "#";
              a.addEventListener("click", function (e) {
                e.preventDefault();
                selectStaff(s.id, s.first_name + " " + s.last_name);
              });
              resultsPanel.appendChild(a);
            });
          }
          var createLink = document.createElement("a");
          createLink.className = "panel-block has-text-info";
          createLink.href = "#";
          createLink.innerHTML =
            '<span class="icon"><i class="fa-solid fa-plus"></i></span> Créer un nouveau bénévole';
          createLink.addEventListener("click", function (e) {
            e.preventDefault();
            createBox.style.display = "block";
            createError.style.display = "none";
          });
          resultsPanel.appendChild(createLink);
          resultsPanel.style.display = "block";
        })
        .catch(function (error) { showStaffSearchError(resultsPanel, error); });
    }, 300);
  });

  if (createBtn)
    createBtn.addEventListener("click", function () {
      var first = document.getElementById("new-staff-first").value.trim();
      var last = document.getElementById("new-staff-last").value.trim();
      var email = document.getElementById("new-staff-email").value.trim();
      var phone = document.getElementById("new-staff-phone").value.trim();
      if (!first || !last) {
        createError.textContent = "Prénom et nom requis";
        createError.style.display = "block";
        return;
      }
      createBtn.disabled = true;
      createError.style.display = "none";
      fetch(prefix + "/api/staff/create-minimal", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          first_name: first,
          last_name: last,
          email: email || undefined,
          phone: phone || undefined,
        }),
      })
        .then(function (r) {
          if (r.status === 409)
            return r.json().then(function (d) {
              throw new Error(d.error);
            });
          if (!r.ok)
            return r.json().then(function (d) {
              throw new Error(d.error || "Erreur serveur");
            });
          return r.json();
        })
        .then(function (s) {
          selectStaff(s.id, s.first_name + " " + s.last_name);
          createBtn.disabled = false;
        })
        .catch(function (err) {
          createError.textContent = err.message;
          createError.style.display = "block";
          createBtn.disabled = false;
        });
    });

  var form = document.getElementById("photo-upload-form");
  if (form)
    form.addEventListener("submit", function (e) {
      e.preventDefault();
      if (!hiddenInput.value) {
        alert("Veuillez sélectionner un photographe");
        return;
      }
      var fileInput = form.querySelector('input[type="file"]');
      if (!fileInput.files.length) {
        alert("Veuillez sélectionner une photo");
        return;
      }
      uploadBtn.disabled = true;
      uploadBtn.querySelector("span:last-child").textContent =
        "Envoi en cours...";
      var formData = new FormData(form);
      fetch(form.action, {
        method: "POST",
        body: formData,
        credentials: "same-origin",
      })
        .then(function (r) {
          if (r.redirected) {
            window.location.href = r.url;
            return;
          }
          if (!r.ok) {
            return r.text().then(function (t) {
              throw new Error(
                "Erreur " + r.status + ": " + t.substring(0, 200),
              );
            });
          }
          window.location.href = prefix + "/photos";
        })
        .catch(function (err) {
          alert("Échec upload: " + err.message);
          uploadBtn.disabled = false;
          uploadBtn.querySelector("span:last-child").textContent =
            "Télécharger";
        });
    });

  // Frontpage toggle checkboxes
  document.querySelectorAll(".frontpage-toggle").forEach(function (cb) {
    cb.addEventListener("change", function () {
      var photoId = cb.dataset.id;
      fetch(prefix + "/api/photos/" + photoId + "/frontpage", {
        method: "POST",
      })
        .then(function (r) {
          return r.json();
        })
        .then(function (data) {
          if (data.is_frontpage !== undefined) {
            cb.checked = data.is_frontpage;
          }
        })
        .catch(function () {
          cb.checked = !cb.checked; // revert on error
        });
    });
  });

  // Staff toggle checkboxes
  document.querySelectorAll(".staff-toggle").forEach(function (cb) {
    cb.addEventListener("change", function () {
      var photoId = cb.dataset.id;
      fetch(prefix + "/api/photos/" + photoId + "/staff", { method: "POST" })
        .then(function (r) {
          return r.json();
        })
        .then(function (data) {
          if (data.is_staff !== undefined) {
            cb.checked = data.is_staff;
          }
        })
        .catch(function () {
          cb.checked = !cb.checked; // revert on error
        });
    });
  });
}

// --- Block: Staff photo carousel ---
function initStaffCarousel(prefix) {
  var container = document.querySelector(".staff-carousel");
  if (!container) return;

  var photos;
  try {
    photos = JSON.parse(container.dataset.photos || "[]");
  } catch (e) {
    photos = [];
  }
  if (photos.length === 0) {
    container.style.display = "none";
    return;
  }

  var pfx = container.dataset.prefix || prefix || "";
  var track = container.querySelector(".staff-carousel-track");
  var prevBtn = container.querySelector(".staff-prev");
  var nextBtn = container.querySelector(".staff-next");

  // Create slide wrappers with img + credit overlay
  photos.forEach(function (photo) {
    var wrapper = document.createElement("div");
    wrapper.className = "staff-carousel-slide";
    var img = document.createElement("img");
    img.src = pfx + "/photos/" + photo.id;
    img.alt = "Staff";
    img.loading = "lazy";
    wrapper.appendChild(img);
    if (photo.name) {
      var credit = document.createElement("span");
      credit.className = "photo-credit";
      credit.textContent = "\u00A9 " + photo.name;
      wrapper.appendChild(credit);
    }
    track.appendChild(wrapper);
  });

  if (photos.length <= 1) {
    prevBtn.style.display = "none";
    nextBtn.style.display = "none";
    return;
  }

  var current = 0;
  var total = photos.length;

  function goTo(idx) {
    current = (idx + total) % total;
    track.style.transform = "translateX(-" + current * 100 + "%)";
  }

  prevBtn.addEventListener("click", function () {
    goTo(current - 1);
  });
  nextBtn.addEventListener("click", function () {
    goTo(current + 1);
  });

  // Auto-advance every 4 seconds
  var timer = setInterval(function () {
    goTo(current + 1);
  }, 4000);

  // Pause auto-advance on hover
  container.addEventListener("mouseenter", function () {
    clearInterval(timer);
  });
  container.addEventListener("mouseleave", function () {
    timer = setInterval(function () {
      goTo(current + 1);
    }, 4000);
  });
}

// --- Scroll calendar to today's column ---
function scrollCalendarToToday() {
  var scroll = document.querySelector(".cal-scroll");
  if (!scroll) return;
  // Find today's column, or fall back to the first non-past column
  var target =
    scroll.querySelector("thead .cal-today") ||
    scroll.querySelector("thead th:not(.cal-past):not(.cal-name-col)");
  if (!target) return;
  // Wait for layout, then scroll so target is visible near the left
  setTimeout(function () {
    // Use offsetLeft relative to the table, which matches scrollLeft space
    var table = scroll.querySelector("table");
    if (!table) return;
    var targetLeft = target.offsetLeft;
    var nameCol = scroll.querySelector(".cal-name-col");
    var nameWidth = nameCol ? nameCol.offsetWidth : 0;
    scroll.scrollLeft = Math.max(0, targetLeft - nameWidth - 16);
  }, 50);
}

// --- Block: Plan 3D (préchargement léger quand on s'apprête à l'ouvrir) ---
(function () {
  var links = document.querySelectorAll('a[href$="/plan/"]');
  if (!links.length) return;
  var done = false;
  function warm(e) {
    if (done) return;
    done = true;
    var base = e.currentTarget.getAttribute("href");
    ["", "lib/three.min.js", "src/interface.js", "js/station.js"].forEach(function (file) {
      var link = document.createElement("link");
      link.rel = "prefetch";
      link.href = base + file;
      document.head.appendChild(link);
    });
  }
  links.forEach(function (link) {
    link.addEventListener("pointerenter", warm, { once: true });
    link.addEventListener("touchstart", warm, { once: true, passive: true });
    link.addEventListener("focus", warm, { once: true });
  });
})();

// --- Block: Mini-plan 3D (chargé quand le plan approche de l'écran) ---
(function () {
  var frame = document.querySelector(".trail-map-frame[data-three]");
  if (!frame || !("IntersectionObserver" in window)) return;
  if (window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  var probe = document.createElement("canvas");
  var context = probe.getContext && probe.getContext("webgl");
  if (!context) return;
  var lose = context.getExtension("WEBGL_lose_context");
  if (lose) lose.loseContext();
  var seen = new IntersectionObserver(function (entries) {
    if (!entries.some(function (e) { return e.isIntersecting; })) return;
    seen.disconnect();
    var script = document.createElement("script");
    script.src = frame.getAttribute("data-three");
    script.async = true;
    document.head.appendChild(script);
  }, { rootMargin: "300px 0px" });
  seen.observe(frame);
})();
