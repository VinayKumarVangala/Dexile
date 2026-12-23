"use strict";

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
let settings = null;
let settingsShown = "";

function showError(message) {
  $("error").textContent = message ?? "";
  $("error").hidden = !message;
}

/** Runs a host command, then refreshes. Errors stay visible until the next action. */
async function act(command, args) {
  showError(null);
  try {
    await invoke(command, args);
  } catch (error) {
    showError(`That did not work: ${error}.`);
  }
  await refresh();
}

function size(bytes) {
  const units = ["bytes", "KB", "MB", "GB", "TB"];
  let unit = 0;
  while (bytes >= 1024 && unit < units.length - 1) {
    bytes /= 1024;
    unit += 1;
  }
  return `${unit ? bytes.toFixed(1) : bytes} ${units[unit]}`;
}

function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.setAttribute("href", `#i-${name}`);
  svg.append(use);
  svg.setAttribute("aria-hidden", "true");
  const badge = document.createElement("span");
  badge.className = "badge";
  badge.append(svg);
  return badge;
}

function row({ title, image, button, action, done }) {
  const item = document.createElement("li");
  const about = document.createElement("div");
  about.className = "about";
  about.append(title, document.createElement("small"));
  if (done !== undefined) about.append(document.createElement("progress"));
  const control = document.createElement("button");
  control.textContent = button;
  control.setAttribute("aria-label", `${button}: ${title}`);
  control.addEventListener("click", action);
  item.append(icon(image), about, control);
  return item;
}

/** Rebuilds a list only when its items change, so that keyboard focus is kept. */
function list(id, items, empty = "") {
  const element = $(id);
  const state = JSON.stringify(items.map(({ key }) => key));
  if (element.dataset.state !== state) {
    element.dataset.state = state;
    element.replaceChildren(...items.map(row));
    if (!items.length && empty) {
      const note = document.createElement("li");
      note.className = "empty";
      note.textContent = empty;
      element.append(note);
    }
  }
  items.forEach(({ detail, done }, index) => {
    const item = element.children[index];
    item.querySelector("small").textContent = detail;
    if (done !== undefined) item.querySelector("progress").value = done;
  });
}

function count(id, number) {
  $(id).textContent = number;
  $(id).hidden = !number;
}

function showPage(name) {
  for (const button of document.querySelectorAll("nav button")) {
    const current = button.dataset.page === name;
    if (current) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
    $(`page-${button.dataset.page}`).hidden = !current;
  }
  document.querySelector("main").scrollTop = 0;
}

function showStatus(view) {
  const { connected } = view;
  $("status").classList.toggle("live", Boolean(connected));
  $("disconnect").hidden = !connected;
  let title = connected ? `${connected.name} is connected` : "Ready for your phone";
  let detail = connected
    ? `Since ${new Date(connected.since * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}`
    : `${view.host_name} at ${view.addresses.map((ip) => `${ip}, port ${view.port}`).join(" or ")}`;

  let problem = "";
  if (view.listen_failed) {
    problem = `Port ${view.port} is in use by another program. Choose a different port in Settings.`;
  } else if (view.public_network_skipped) {
    problem =
      "Windows marks this network as public, so DEXILE is not listening on it. If this is your own Wi-Fi or hotspot, " +
      "you can allow it. Windows Firewall may also ask for permission.";
  } else if (!view.addresses.length) {
    problem = "Connect this computer to the same Wi-Fi or hotspot as your phone.";
  }
  if (!connected && !view.addresses.length) {
    title = "Not reachable yet";
    detail = view.host_name;
  }
  $("status-title").textContent = title;
  $("status-detail").textContent = detail;
  $("network-warning").hidden = !problem;
  $("network-text").textContent = problem;
  $("allow-public").hidden = !view.public_network_skipped || view.listen_failed;
}

function showPairing({ pairing, qr_svg, host_name }) {
  const attempt = pairing?.attempt;
  $("pair-name").textContent = host_name;
  $("open-pairing").hidden = Boolean(pairing);
  $("close-pairing").hidden = !pairing || Boolean(attempt);
  $("qr-area").hidden = !pairing || Boolean(attempt);
  $("attempt").hidden = !attempt;
  if (attempt) {
    $("attempt-name").textContent = attempt.device_name;
    $("attempt-code").textContent = attempt.code ?? "";
    $("attempt-code").hidden = $("attempt-help").hidden = !attempt.code;
  }
  if (!pairing) return;
  $("qr").hidden = !qr_svg;
  if (qr_svg) $("qr").src = `data:image/svg+xml,${encodeURIComponent(qr_svg)}`;
  $("qr-time").textContent = qr_svg ? `New code in ${pairing.seconds_left} s` : "No network to pair over.";
}

function showSettings(next) {
  settings = next;
  $("folder").textContent = next.receive_folder;
  $("open-badge").hidden = $("open-warning").hidden = !next.open_to_connect;
  const state = JSON.stringify(next);
  // Leave the fields alone while the user edits them.
  if (state === settingsShown) return;
  settingsShown = state;
  for (const input of document.querySelectorAll("[data-setting]")) input.checked = next[input.dataset.setting];
  $("max-size").value = Math.round(next.max_file_bytes / 1048576);
  $("port").value = next.port;
}

async function change(edit) {
  await act("change_settings", { settings: { ...settings, ...edit } });
}

async function refresh() {
  let view;
  try {
    view = await invoke("view");
  } catch (error) {
    showError(`DEXILE is not responding: ${error}.`);
    return;
  }
  showStatus(view);
  showPairing(view);
  showSettings(view.settings);
  count("device-count", view.devices.length);
  count("file-count", view.shared.length + view.transfers.length);
  list(
    "devices",
    view.devices.map(({ id, name, paired_at, joined_openly }) => ({
      key: id,
      image: "phone",
      title: name,
      detail:
        view.connected?.device === id
          ? "Connected now"
          : `${joined_openly ? "Joined without approval" : "Paired"} on ${new Date(paired_at * 1000).toLocaleDateString()}`,
      button: "Remove",
      action: () => act("revoke", { id }),
    })),
    "No phones yet. Go to Home to pair one.",
  );
  list(
    "shared",
    view.shared.map(({ id, name }) => ({
      key: id,
      image: "file",
      title: name,
      detail: "Ready to download",
      button: "Remove",
      action: () => act("stop_sharing", { id }),
    })),
    "No files yet. Add some and they appear on your phone.",
  );
  list(
    "transfers",
    view.transfers.map(({ id, name, incoming, size: total, done }) => ({
      key: id,
      image: incoming ? "down" : "up",
      title: name,
      detail: `${incoming ? "Receiving" : "Sending"} ${size(done)} of ${size(total)}`,
      done: total ? done / total : 1,
      button: "Cancel",
      action: () => act("cancel_transfer", { id }),
    })),
  );
}

for (const button of document.querySelectorAll("nav button")) {
  button.addEventListener("click", () => showPage(button.dataset.page));
}
$("disconnect").addEventListener("click", () => act("disconnect"));
$("open-pairing").addEventListener("click", () => act("open_pairing"));
$("close-pairing").addEventListener("click", () => act("close_pairing"));
$("approve").addEventListener("click", () => act("decide_pairing", { approved: true }));
$("reject").addEventListener("click", () => act("decide_pairing", { approved: false }));
$("share").addEventListener("click", () => act("share_files"));
$("allow-public").addEventListener("click", () => change({ allow_public_networks: true }));
$("change-folder").addEventListener("click", async () => {
  const folder = await invoke("pick_folder");
  if (folder) await change({ receive_folder: folder });
});
for (const input of document.querySelectorAll("[data-setting]")) {
  input.addEventListener("change", async () => {
    await change({ [input.dataset.setting]: input.checked });
    // Shows the saved value if saving failed.
    input.checked = settings[input.dataset.setting];
  });
}
$("max-size").addEventListener("change", ({ target }) => {
  if (target.reportValidity()) change({ max_file_bytes: Number(target.value) * 1048576 });
});
$("port").addEventListener("change", ({ target }) => {
  if (target.reportValidity()) change({ port: Number(target.value) });
});

refresh();
setInterval(refresh, 1000);
