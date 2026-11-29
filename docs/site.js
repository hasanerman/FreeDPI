const RELEASES = "https://github.com/hasanerman/FreeDPI/releases/latest";
const API = "https://api.github.com/repos/hasanerman/FreeDPI/releases/latest";

const PATTERNS = {
  windows: /_x64-setup\.exe$/,
  macos: /_universal\.dmg$/,
  linux: /_amd64\.deb$/,
};

function detectPlatform() {
  const platform = (navigator.userAgentData?.platform || navigator.platform || navigator.userAgent).toLowerCase();
  if (platform.includes("win")) return "windows";
  if (platform.includes("mac")) return "macos";
  if (platform.includes("linux") && !/android/i.test(navigator.userAgent)) return "linux";
  return null;
}

async function setupDownload() {
  const button = document.getElementById("download");
  const meta = document.getElementById("download-meta");
  if (!button) return;
  const platform = detectPlatform();
  button.href = RELEASES;
  if (platform && button.dataset[platform]) button.querySelector("span").textContent = button.dataset[platform];
  try {
    const response = await fetch(API, { headers: { Accept: "application/vnd.github+json" } });
    if (!response.ok) return;
    const release = await response.json();
    const asset = platform ? release.assets.find((a) => PATTERNS[platform].test(a.name)) : null;
    if (asset) button.href = asset.browser_download_url;
    if (meta && release.tag_name) meta.textContent = meta.dataset.template.replace("{version}", release.tag_name);
  } catch {
    button.href = RELEASES;
  }
}

async function setupStars() {
  const target = document.getElementById("stars");
  if (!target) return;
  try {
    const response = await fetch("https://api.github.com/repos/hasanerman/FreeDPI");
    if (!response.ok) return;
    const repo = await response.json();
    target.textContent = String(repo.stargazers_count);
  } catch {
    target.textContent = "";
  }
}

setupDownload();
setupStars();
