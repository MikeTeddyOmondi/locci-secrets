// ── State ─────────────────────────────────────────────────────────────────────
const state = {
  serverUrl:  localStorage.getItem('ls_server') || 'http://localhost:4000',
  token:      localStorage.getItem('ls_token')  || '',
  projects:   [],
  activeProject: null,
  activeEnv:  'production',
  view:       'projects',
};

// ── DOM refs ──────────────────────────────────────────────────────────────────
const $ = id => document.getElementById(id);
const serverInput  = $('server-url');
const tokenInput   = $('admin-token');
const connectBtn   = $('connect-btn');
const modalOverlay = $('modal-overlay');
const modalTitle   = $('modal-title');
const modalBody    = $('modal-body');
const toast        = $('toast');

// ── API ───────────────────────────────────────────────────────────────────────
async function api(method, path, body) {
  const url = `${state.serverUrl}/api/v1${path}`;
  const res = await fetch(url, {
    method,
    headers: {
      'Authorization': `Bearer ${state.token}`,
      'Content-Type':  'application/json',
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  if (res.status === 204) return null;
  const data = await res.json();
  if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
  return data;
}

// ── Toast ─────────────────────────────────────────────────────────────────────
function showToast(msg, type = 'success') {
  const el = document.createElement('div');
  el.className = `toast-msg toast-${type}`;
  el.textContent = msg;
  toast.appendChild(el);
  setTimeout(() => el.remove(), 3000);
}

// ── Modal ─────────────────────────────────────────────────────────────────────
function openModal(title, bodyHtml) {
  modalTitle.textContent = title;
  modalBody.innerHTML    = bodyHtml;
  modalOverlay.classList.remove('hidden');
}
function closeModal() { modalOverlay.classList.add('hidden'); }
$('modal-close').onclick = closeModal;
modalOverlay.onclick = e => { if (e.target === modalOverlay) closeModal(); };

// ── Navigation ────────────────────────────────────────────────────────────────
function showView(name) {
  state.view = name;
  document.querySelectorAll('.view').forEach(v => v.classList.remove('active'));
  document.querySelectorAll('.nav-btn').forEach(b => b.classList.remove('active'));
  $(`view-${name}`).classList.add('active');
  document.querySelector(`[data-view="${name}"]`).classList.add('active');
}

document.querySelectorAll('.nav-btn').forEach(btn => {
  btn.onclick = () => {
    if (!btn.disabled) {
      showView(btn.dataset.view);
      if (btn.dataset.view === 'secrets') loadSecrets();
      if (btn.dataset.view === 'tokens')  loadTokens();
    }
  };
});

// ── Connect ───────────────────────────────────────────────────────────────────
connectBtn.onclick = async () => {
  state.serverUrl = serverInput.value.trim().replace(/\/$/, '');
  state.token     = tokenInput.value.trim();
  localStorage.setItem('ls_server', state.serverUrl);
  localStorage.setItem('ls_token',  state.token);
  await loadProjects();
};

// Pre-fill saved values
serverInput.value = state.serverUrl;
tokenInput.value  = state.token;

// ── Projects ──────────────────────────────────────────────────────────────────
async function loadProjects() {
  try {
    state.projects = await api('GET', '/projects');
    renderProjects();
    showToast(`Loaded ${state.projects.length} projects`);
  } catch (e) {
    showToast(`Connection failed: ${e.message}`, 'error');
  }
}

function renderProjects() {
  const list = $('projects-list');
  if (!state.projects.length) {
    list.innerHTML = `<div class="empty"><div class="empty-icon">📁</div>No projects yet</div>`;
    return;
  }
  list.innerHTML = state.projects.map(p => `
    <div class="card" data-id="${p.id}">
      <div class="card-title">${esc(p.name)}</div>
      <div class="card-desc">${esc(p.description || '')}</div>
      <div class="card-meta">
        <span class="card-date">${fmtDate(p.created_at)}</span>
        <div class="card-actions">
          <button class="btn btn-ghost" onclick="selectProject('${p.id}', event)">Open</button>
          <button class="btn btn-danger" onclick="deleteProject('${p.id}', event)">Delete</button>
        </div>
      </div>
    </div>
  `).join('');
}

window.selectProject = (id, e) => {
  e?.stopPropagation();
  state.activeProject = state.projects.find(p => p.id === id);
  $('nav-secrets').disabled = false;
  $('nav-tokens').disabled  = false;
  showView('secrets');
  loadSecrets();
};

window.deleteProject = async (id, e) => {
  e?.stopPropagation();
  if (!confirm('Delete this project and all its secrets?')) return;
  try {
    await api('DELETE', `/projects/${id}`);
    showToast('Project deleted');
    loadProjects();
  } catch (err) {
    showToast(err.message, 'error');
  }
};

$('new-project-btn').onclick = () => {
  openModal('New Project', `
    <div class="form-group"><label>Name</label><input id="f-name" placeholder="my-service" /></div>
    <div class="form-group"><label>Description</label><input id="f-desc" placeholder="Optional" /></div>
    <div class="form-actions">
      <button class="btn btn-ghost" onclick="closeModal()">Cancel</button>
      <button class="btn btn-primary" onclick="submitNewProject()">Create</button>
    </div>
  `);
  setTimeout(() => $('f-name')?.focus(), 50);
};

window.submitNewProject = async () => {
  const name = $('f-name').value.trim();
  const desc = $('f-desc').value.trim();
  if (!name) { showToast('Name is required', 'error'); return; }
  try {
    await api('POST', '/projects', { name, description: desc || null });
    closeModal();
    showToast('Project created');
    loadProjects();
  } catch (err) {
    showToast(err.message, 'error');
  }
};

// ── Secrets ───────────────────────────────────────────────────────────────────
const ENVS = ['production', 'staging', 'development'];

async function loadSecrets() {
  if (!state.activeProject) return;
  $('secrets-title').textContent = `${state.activeProject.name} — Secrets`;

  // Render env tabs
  $('env-tabs').innerHTML = ENVS.map(e => `
    <button class="env-tab ${e === state.activeEnv ? 'active' : ''}"
            onclick="switchEnv('${e}')">${e}</button>
  `).join('');

  try {
    const secrets = await api('GET', `/projects/${state.activeProject.id}/secrets?env=${state.activeEnv}`);
    renderSecrets(secrets);
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function renderSecrets(secrets) {
  const body = $('secrets-body');
  if (!secrets.length) {
    body.innerHTML = `<tr><td colspan="5"><div class="empty"><div class="empty-icon">🔑</div>No secrets in ${state.activeEnv}</div></td></tr>`;
    return;
  }
  body.innerHTML = secrets.map(s => `
    <tr>
      <td class="secret-key">${esc(s.key)}</td>
      <td><span class="badge badge-${s.kind}">${s.kind}</span></td>
      <td style="color:var(--text-muted)">${esc(s.comment || '—')}</td>
      <td style="color:var(--text-muted);font-size:11px">${fmtDate(s.updated_at)}</td>
      <td>
        <div style="display:flex;gap:6px">
          <button class="btn btn-ghost" onclick="copySecret('${esc(s.value)}')">Copy</button>
          <button class="btn btn-ghost" onclick="editSecret('${s.id}', '${esc(s.key)}', '${esc(s.value)}', '${esc(s.comment || '')}')">Edit</button>
          <button class="btn btn-danger" onclick="deleteSecret('${s.id}')">Del</button>
        </div>
      </td>
    </tr>
  `).join('');
}

window.switchEnv = env => {
  state.activeEnv = env;
  loadSecrets();
};

window.copySecret = async value => {
  await navigator.clipboard.writeText(value);
  showToast('Copied to clipboard');
};

window.editSecret = (id, key, value, comment) => {
  openModal(`Edit: ${key}`, `
    <div class="form-group"><label>Value</label><textarea id="f-value">${esc(value)}</textarea></div>
    <div class="form-group"><label>Comment</label><input id="f-comment" value="${esc(comment)}" /></div>
    <div class="form-actions">
      <button class="btn btn-ghost" onclick="closeModal()">Cancel</button>
      <button class="btn btn-primary" onclick="submitEditSecret('${id}')">Save</button>
    </div>
  `);
};

window.submitEditSecret = async id => {
  const value   = $('f-value').value;
  const comment = $('f-comment').value;
  try {
    await api('PUT', `/projects/${state.activeProject.id}/secrets/${id}`, { value, comment });
    closeModal();
    showToast('Secret updated');
    loadSecrets();
  } catch (err) {
    showToast(err.message, 'error');
  }
};

window.deleteSecret = async id => {
  if (!confirm('Delete this secret?')) return;
  try {
    await api('DELETE', `/projects/${state.activeProject.id}/secrets/${id}`);
    showToast('Secret deleted');
    loadSecrets();
  } catch (err) {
    showToast(err.message, 'error');
  }
};

$('new-secret-btn').onclick = () => {
  openModal('New Secret', `
    <div class="form-group"><label>Key</label><input id="f-key" placeholder="DATABASE_URL" /></div>
    <div class="form-group"><label>Value</label><textarea id="f-val" placeholder="postgres://..."></textarea></div>
    <div class="form-group">
      <label>Kind</label>
      <select id="f-kind">
        <option value="generic">Generic</option>
        <option value="env_var">Env Var</option>
        <option value="api_key">API Key</option>
        <option value="certificate">Certificate</option>
      </select>
    </div>
    <div class="form-group"><label>Comment</label><input id="f-comment" placeholder="Optional" /></div>
    <div class="form-actions">
      <button class="btn btn-ghost" onclick="closeModal()">Cancel</button>
      <button class="btn btn-primary" onclick="submitNewSecret()">Save</button>
    </div>
  `);
  setTimeout(() => $('f-key')?.focus(), 50);
};

window.submitNewSecret = async () => {
  const key     = $('f-key').value.trim();
  const value   = $('f-val').value;
  const kind    = $('f-kind').value;
  const comment = $('f-comment').value.trim();
  if (!key || !value) { showToast('Key and value are required', 'error'); return; }
  try {
    await api('POST', `/projects/${state.activeProject.id}/secrets`, {
      environment: state.activeEnv, key, value, kind, comment: comment || null,
    });
    closeModal();
    showToast('Secret saved');
    loadSecrets();
  } catch (err) {
    showToast(err.message, 'error');
  }
};

// ── Tokens ────────────────────────────────────────────────────────────────────
async function loadTokens() {
  if (!state.activeProject) return;
  try {
    const tokens = await api('GET', `/projects/${state.activeProject.id}/tokens`);
    renderTokens(tokens);
  } catch (err) {
    showToast(err.message, 'error');
  }
}

function renderTokens(tokens) {
  const list = $('tokens-list');
  if (!tokens.length) {
    list.innerHTML = `<div class="empty"><div class="empty-icon">🗝️</div>No tokens yet</div>`;
    return;
  }
  list.innerHTML = tokens.map(t => `
    <div class="card">
      <div class="card-title">${esc(t.name)}</div>
      <div class="card-desc">Env: <strong>${esc(t.environment)}</strong></div>
      <div class="card-meta">
        <span class="card-date">${t.expires_at ? `Expires ${fmtDate(t.expires_at)}` : 'No expiry'}</span>
        <button class="btn btn-danger" onclick="revokeToken('${t.id}')">Revoke</button>
      </div>
    </div>
  `).join('');
}

window.revokeToken = async id => {
  if (!confirm('Revoke this token? It will stop working immediately.')) return;
  try {
    await api('DELETE', `/projects/${state.activeProject.id}/tokens/${id}`);
    showToast('Token revoked');
    loadTokens();
  } catch (err) {
    showToast(err.message, 'error');
  }
};

$('new-token-btn').onclick = () => {
  openModal('New API Token', `
    <div class="form-group"><label>Name</label><input id="f-name" placeholder="ci-pipeline" /></div>
    <div class="form-group">
      <label>Environment</label>
      <select id="f-env">
        ${ENVS.map(e => `<option value="${e}">${e}</option>`).join('')}
      </select>
    </div>
    <div class="form-actions">
      <button class="btn btn-ghost" onclick="closeModal()">Cancel</button>
      <button class="btn btn-primary" onclick="submitNewToken()">Create</button>
    </div>
  `);
  setTimeout(() => $('f-name')?.focus(), 50);
};

window.submitNewToken = async () => {
  const name = $('f-name').value.trim();
  const env  = $('f-env').value;
  if (!name) { showToast('Name is required', 'error'); return; }
  try {
    const result = await api('POST', `/projects/${state.activeProject.id}/tokens`, {
      project_id: state.activeProject.id, name, environment: env,
    });
    // Show the raw token — only chance to see it
    openModal('Token Created', `
      <p class="token-warn">⚠️ Copy this token now — it will not be shown again.</p>
      <div class="token-reveal">${result.raw}</div>
      <p style="color:var(--text-muted);font-size:11px;margin-bottom:16px">
        Use it as: <code>Authorization: Bearer ${result.raw}</code>
      </p>
      <div class="form-actions">
        <button class="btn btn-primary" onclick="navigator.clipboard.writeText('${result.raw}');showToast('Copied')">Copy Token</button>
        <button class="btn btn-ghost" onclick="closeModal();loadTokens()">Done</button>
      </div>
    `);
  } catch (err) {
    showToast(err.message, 'error');
  }
};

// ── Helpers ───────────────────────────────────────────────────────────────────
function esc(str) {
  return String(str)
    .replace(/&/g,'&amp;').replace(/</g,'&lt;')
    .replace(/>/g,'&gt;').replace(/"/g,'&quot;')
    .replace(/'/g,'&#39;');
}

function fmtDate(iso) {
  return new Date(iso).toLocaleDateString('en-KE', {
    day: '2-digit', month: 'short', year: 'numeric',
  });
}

// ── Init ──────────────────────────────────────────────────────────────────────
if (state.token) loadProjects();
