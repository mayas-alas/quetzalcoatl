// Deliberate release operation, run only from trusted default-branch Actions code.
// Candidate archives are data: never check out or execute their scripts.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { createReadStream, mkdtempSync, openSync, closeSync, readFileSync, statSync, writeFileSync, appendFileSync } from 'node:fs';
import { join } from 'node:path';

const env = process.env;
const repo = 'mayas-alas/quetzalcoatl';
assert.equal(env.GITHUB_ACTIONS, 'true');
assert.equal(env.GITHUB_EVENT_NAME, 'workflow_dispatch');
assert.equal(env.GITHUB_REPOSITORY, repo);
const event = JSON.parse(readFileSync(env.GITHUB_EVENT_PATH, 'utf8'));
assert.equal(String(event.inputs.publish), 'true');
const { candidate_run_id: runId, candidate_sha: sha, release_tag: tag, acceptance_url: evidence } = event.inputs;
assert.match(runId, /^[1-9][0-9]{0,15}$/);
assert.match(sha, /^[a-f0-9]{40}$/);
assert.match(tag, /^gnx-preview-v\d+\.\d+\.\d+$/);
const comment = /^https:\/\/github\.com\/mayas-alas\/quetzalcoatl\/(?:pull|issues)\/([1-9][0-9]*)#issuecomment-([1-9][0-9]*)$/.exec(evidence);
assert(comment, 'Acceptance must link a repository issue/PR comment, without credentials');
assert(env.GH_TOKEN && env.RUNNER_TEMP);
const root = `https://api.github.com/repos/${repo}`;
const headers = { Authorization: `Bearer ${env.GH_TOKEN}`, Accept: 'application/vnd.github+json', 'Content-Type': 'application/json' };
async function api(path, { method = 'GET', body, optional = false } = {}) {
  const response = await fetch(path ? `${root}/${path}` : root, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
  if (optional && response.status === 404) return null;
  assert(response.ok, `GitHub ${method} ${path}: HTTP ${response.status}; inspect state before retrying mutations`);
  return response.json();
}
const metadata = await api('');
assert.equal(env.GITHUB_REF, `refs/heads/${metadata.default_branch}`, 'Publication must run on the default branch');
const run = await api(`actions/runs/${runId}`);
assert.equal(run.status, 'completed');
assert.equal(run.conclusion, 'success');
assert.equal(run.head_sha, sha);
assert.equal(run.repository.full_name, repo);
assert.equal(run.head_repository.full_name, repo, 'Fork candidates must be repackaged after integration');
assert(['push', 'pull_request', 'workflow_dispatch'].includes(run.event));
const workflow = await api('actions/workflows/preview-linux.yml');
assert.equal(run.workflow_id, workflow.id);
assert.equal(run.path.split('@')[0], '.github/workflows/preview-linux.yml');
const comparison = await api(`compare/${sha}...${env.GITHUB_SHA}`);
assert(['ahead', 'identical'].includes(comparison.status), 'Candidate SHA must already be integrated into this default-branch revision');
const source = await api(`contents/stacks/preview/manifest.json?ref=${sha}`);
const expected = JSON.parse(Buffer.from(source.content, 'base64').toString('utf8'));
assert.equal(expected.name, 'gnx-preview');
assert.match(expected.version, /^\d+\.\d+\.\d+$/);
assert.equal(tag, `gnx-preview-v${expected.version}`, 'Tag must match the candidate manifest version');
const artifacts = await api(`actions/runs/${runId}/artifacts?per_page=100`);
assert.equal(artifacts.total_count, 1, 'Run must contain exactly one candidate artifact');
assert.equal(artifacts.artifacts.length, 1);
const artifact = artifacts.artifacts[0];
assert.equal(artifact.name, `gnx-preview-linux-${sha}`);
assert.equal(artifact.expired, false);
assert.equal(artifact.workflow_run.head_sha, sha);
assert.match(artifact.digest, /^sha256:[a-f0-9]{64}$/);
assert(artifact.size_in_bytes > 0 && artifact.size_in_bytes < 1024 ** 3, 'Candidate ZIP exceeds the supported 1 GiB bound');
const directory = mkdtempSync(join(env.RUNNER_TEMP, 'gnx-preview-release-'));
const zip = join(directory, 'candidate.zip');
const download = await fetch(`${root}/actions/artifacts/${artifact.id}/zip`, { headers });
assert(download.ok && download.url.startsWith('https://'), 'Candidate download failed');
const bytes = Buffer.from(await download.arrayBuffer());
assert.equal(bytes.length, artifact.size_in_bytes);
assert.equal(`sha256:${createHash('sha256').update(bytes).digest('hex')}`, artifact.digest, 'Artifact ZIP digest differs from GitHub metadata');
writeFileSync(zip, bytes);
const command = (name, args, options = {}) => execFileSync(name, args, { encoding: 'utf8', maxBuffer: 128 * 1024, ...options });
const bundleName = `gnx-preview-${expected.version}.tar.gz`;
const names = [bundleName, 'manifest.json', 'provenance.json', 'SHA256SUMS'];
const prefix = `gnx-preview-${expected.version}-${sha}/`;
const entries = command('unzip', ['-Z1', zip]).trim().split('\n');
assert.deepEqual(entries.filter((entry) => entry !== prefix).sort(), names.map((name) => prefix + name).sort(), 'Unexpected/duplicate ZIP entries');
for (const name of names) {
  // Read named entries into fixed files; ZIP paths, modes and symlinks never govern extraction.
  const fd = openSync(join(directory, name), 'wx');
  try { command('unzip', ['-p', zip, prefix + name], { stdio: ['ignore', fd, 'pipe'] }); }
  finally { closeSync(fd); }
  assert(statSync(join(directory, name)).size <= (name === bundleName ? 1024 ** 3 : 64 * 1024));
}
async function hash(file) {
  const digest = createHash('sha256');
  for await (const chunk of createReadStream(file)) digest.update(chunk);
  return digest.digest('hex');
}
const checksums = new Map();
for (const line of readFileSync(join(directory, 'SHA256SUMS'), 'utf8').trimEnd().split('\n')) {
  const match = /^([a-f0-9]{64})  ([a-zA-Z0-9.-]+)$/.exec(line);
  assert(match && names.slice(0, 3).includes(match[2]) && !checksums.has(match[2]), 'Invalid checksum entry');
  checksums.set(match[2], match[1]);
}
assert.equal(checksums.size, 3);
for (const [name, digest] of checksums) assert.equal(await hash(join(directory, name)), digest, `Checksum mismatch: ${name}`);
const manifest = JSON.parse(readFileSync(join(directory, 'manifest.json'), 'utf8'));
const provenance = JSON.parse(readFileSync(join(directory, 'provenance.json'), 'utf8'));
assert.deepEqual(manifest, expected, 'Candidate manifest differs from its reviewed source SHA');
assert.equal(provenance.schema, 1);
assert.equal(provenance.source, `https://github.com/${repo}`);
assert.equal(provenance.commit, sha);
assert.equal(provenance.version, manifest.version);
assert.deepEqual(provenance.desktop, manifest.desktop);
assert.deepEqual(provenance.images, manifest.images);
for (const name of ['manifest.json', 'provenance.json']) {
  assert.equal(command('tar', ['-xOzf', join(directory, bundleName), `./${name}`]), readFileSync(join(directory, name), 'utf8'), `Inner ${name} differs`);
}
const acceptance = await api(`issues/comments/${comment[2]}`);
assert.equal(acceptance.issue_url, `${root}/issues/${comment[1]}`);
for (const required of [sha, checksums.get(bundleName), 'https://ui.kernel.gnx', 'https://notas.gnx', 'https://compute.gnx']) {
  assert(acceptance.body.includes(required), 'Acceptance comment must bind SHA, bundle checksum and all three HTTPS origins');
}
async function tagCommit() {
  const ref = await api(`git/ref/tags/${tag}`, { optional: true });
  if (!ref) return null;
  let object = ref.object;
  for (let depth = 0; object.type === 'tag' && depth < 4; depth++) object = (await api(`git/tags/${object.sha}`)).object;
  assert.equal(object.type, 'commit');
  assert.equal(object.sha, sha, 'Existing tag points at another SHA; never move it');
  return object.sha;
}
await tagCommit();
// The by-tag REST endpoint can omit drafts. Inventory them through gh as well.
const releases = JSON.parse(command('gh', ['release', 'list', '--repo', repo, '--limit', '1000', '--json', 'tagName']));
assert(releases.length < 1000, 'Release inventory may be truncated; inspect before publishing');
assert(!releases.some((release) => release.tagName === tag), 'Release already exists; inspect it without replacing assets or retrying publication');
const notes = join(directory, 'release-notes.md');
writeFileSync(notes, `GNX Preview ${manifest.version}\n\nCandidate: https://github.com/${repo}/actions/runs/${runId}\nSource: ${sha}\nArtifact ID: ${artifact.id}\nArtifact ZIP: ${artifact.digest}\nBundle SHA-256: ${checksums.get(bundleName)}\nAcceptance: ${evidence}\nPublished deliberately by ${env.GITHUB_ACTOR} from https://github.com/${repo}/actions/runs/${env.GITHUB_RUN_ID}\n`);
// All validation precedes writes. Partial/unknown results remain for manual inspection.
if (!await tagCommit()) await api('git/refs', { method: 'POST', body: { ref: `refs/tags/${tag}`, sha } });
command('gh', ['release', 'create', tag, ...names.map((name) => join(directory, name)), '--repo', repo, '--verify-tag', '--draft', '--prerelease', '--latest=false', '--title', `GNX Preview ${manifest.version}`, '--notes-file', notes]);
const { databaseId } = JSON.parse(command('gh', ['release', 'view', tag, '--repo', repo, '--json', 'databaseId']));
assert(Number.isSafeInteger(databaseId) && databaseId > 0);
const release = await api(`releases/${databaseId}`);
assert.equal(release.draft, true);
assert.deepEqual(release.assets.map((asset) => asset.name).sort(), [...names].sort());
for (const asset of release.assets) {
  assert.equal(asset.size, statSync(join(directory, asset.name)).size);
  assert.equal(asset.digest, `sha256:${await hash(join(directory, asset.name))}`, `Uploaded asset differs: ${asset.name}`);
}
await tagCommit();
command('gh', ['release', 'edit', tag, '--repo', repo, '--draft=false', '--prerelease', '--latest=false']);
const published = await api(`releases/${databaseId}`);
assert.equal(published.draft, false);
await tagCommit();
appendFileSync(env.GITHUB_STEP_SUMMARY, `Published [${tag}](${published.html_url}) from reviewed run ${runId}, SHA ${sha}, artifact ${artifact.id}.\n\nAcceptance: ${evidence}\n`);
