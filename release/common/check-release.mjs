// Validate release version, MSI mapping, prerelease convention, and bilingual changelogs.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { channelBase, channelOf, msiVersion } from "./config.mjs";
import { isPrerelease, root, workspaceVersion } from "./version.mjs";

const PRERELEASE_PATTERN = /^\d+\.\d+\.\d+-(alpha|beta|rc)\.\d+$/;
const CHANGELOG_FILES = ["CHANGELOG.md", "CHANGELOG.zh-CN.md"];

function escapeRegExp(text) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function hasChangelogEntry(directory, fileName, version) {
  const content = readFileSync(join(directory, fileName), "utf8");
  const headingRe = new RegExp(`^## ${escapeRegExp(version)} · \\d{4}-\\d{2}-\\d{2}$`, "m");
  return headingRe.test(content);
}

export function checkRelease({ directory = root, version, requireChangelog = true } = {}) {
  const resolved = version ?? workspaceVersion(directory);
  const msi = msiVersion(resolved);
  const prerelease = isPrerelease(resolved);

  if (prerelease) {
    if (!PRERELEASE_PATTERN.test(resolved)) {
      throw new Error(`prerelease version must match X.Y.Z-(alpha|beta|rc).N: ${resolved}`);
    }
    const suffix = Number(resolved.split(".").at(-1));
    if (!Number.isInteger(suffix) || suffix < 1) {
      throw new Error(`prerelease numeric suffix must be >= 1: ${resolved}`);
    }
  }

  if (requireChangelog) {
    for (const fileName of CHANGELOG_FILES) {
      if (!hasChangelogEntry(directory, fileName, resolved)) {
        throw new Error(`${fileName} is missing heading "## ${resolved} · YYYY-MM-DD"`);
      }
    }
  }

  return {
    version: resolved,
    channel: channelOf(resolved),
    msiVersion: msi,
    updateBase: channelBase(resolved),
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const args = process.argv.slice(2);
    const result = checkRelease({ requireChangelog: !args.includes("--skip-changelog") });
    console.log(
      `Release check passed: version=${result.version} channel=${result.channel} msi=${result.msiVersion} updateBase=${result.updateBase}`,
    );
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
