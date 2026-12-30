// Epic & GOG Cloud Saves UI (Game Details card + Big Picture conflict dialog).
(() => {
  const invoke = window.__TAURI__?.core?.invoke;
  const listen = window.__TAURI__?.event?.listen;

  const esc = (s) =>
    String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');

  const tx = (key, vars) => {
    let out = typeof t === 'function' ? t(key) : key;
    if (vars) {
      for (const [k, v] of Object.entries(vars)) {
        out = out.replace(new RegExp('\\{' + k + '\\}', 'g'), String(v));
      }
    }
    return out;
  };

  const fmtDate = (unix) => {
    if (!unix) return tx('cs_conflict_unknown_date');
    try {
      return new Date(unix * 1000).toLocaleString();
    } catch {
      return String(unix);
    }
  };

  const fmtBytes = (bytes) => {
    if (typeof formatBytes === 'function') return formatBytes(bytes) || '0 B';
    if (!bytes) return '0 B';
    if (bytes < 1024) return bytes + ' B';
    if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + ' KiB';
    return (bytes / (1024 * 1024)).toFixed(1) + ' MiB';
  };

  const notify = (msg) => {
    if (typeof toast === 'function') toast(msg);
  };

  let currentGame = null;
  let currentInfo = null;
  let syncing = false;
  let activeConflict = null;

  function statusMeta(status) {
    switch (status) {
      case 'steam_managed': return { label: tx('cs_status_steam'), cls: 'cs-pill-ok' };
      case 'synced': return { label: tx('cs_status_synced'), cls: 'cs-pill-ok' };
      case 'syncing': return { label: tx('cs_status_syncing'), cls: 'cs-pill-warn' };
      case 'conflict': return { label: tx('cs_status_conflict'), cls: 'cs-pill-warn' };
      case 'error': return { label: tx('cs_status_error'), cls: 'cs-pill-err' };
      case 'disabled': return { label: tx('cs_status_disabled'), cls: 'cs-pill-muted' };
      case 'unsupported': return { label: tx('cs_status_unsupported'), cls: 'cs-pill-muted' };
      default: return { label: tx('cs_status_never'), cls: 'cs-pill-muted' };
    }
  }

  function directionLabel(dir) {
    if (dir === 'upload') return tx('cs_dir_upload');
    if (dir === 'download') return tx('cs_dir_download');
    if (dir === 'up_to_date') return tx('cs_dir_uptodate');
    return '';
  }

  function renderCard() {
    const card = document.getElementById('gd-cloud-saves-card');
    if (!card) return;
    if (!currentGame || !['steam', 'epic', 'gog'].includes(currentGame.store)) {
      card.hidden = true;
      return;
    }
    card.hidden = false;

    const pill = document.getElementById('gd-cs-pill');
    const syncBtn = document.getElementById('gd-cs-sync');
    const resolveBtn = document.getElementById('gd-cs-resolve');
    const body = document.getElementById('gd-cs-body');
    if (!pill || !syncBtn || !resolveBtn || !body) return;

    const info = currentInfo;
    if (!info) {
      pill.textContent = tx('cs_status_never');
      pill.className = 'hero-pill cs-pill-muted';
      pill.hidden = false;
      syncBtn.hidden = true;
      resolveBtn.hidden = true;
      body.innerHTML = '';
      return;
    }

    const st = syncing ? 'syncing' : info.status;
    const meta = statusMeta(st);
    pill.textContent = meta.label;
    pill.className = 'hero-pill ' + meta.cls;
    pill.hidden = false;

    if (info.steam_managed) {
      syncBtn.hidden = true;
      resolveBtn.hidden = true;
      body.innerHTML = '<p class="setting-hint">' + esc(tx('cs_steam_note')) + '</p>';
      return;
    }

    const hasConflict = !!info.pending_conflict;
    syncBtn.hidden = !info.enabled || !info.tool_ready || !info.signed_in;
    syncBtn.disabled = syncing;
    syncBtn.textContent = syncing ? tx('cs_status_syncing') : tx('cs_sync_now');
    resolveBtn.hidden = !hasConflict;
    resolveBtn.textContent = tx('cs_resolve_conflict');

    const parts = [];
    parts.push(
      '<div class="cs-row">' +
        '<label class="cs-toggle">' +
          '<input id="gd-cs-enabled" type="checkbox"' + (info.enabled ? ' checked' : '') + '>' +
          '<span>' + esc(tx('cs_toggle_label')) + '</span>' +
        '</label>' +
      '</div>'
    );

    if (!info.tool_ready) {
      parts.push('<p class="setting-hint">' + esc(tx('cs_tool_missing')) + '</p>');
    } else if (!info.signed_in) {
      parts.push('<p class="setting-hint">' + esc(tx('cs_not_signed_in')) + '</p>');
    }

    if (info.last_error) {
      parts.push('<div class="cs-error-banner" role="alert">' + esc(info.last_error) + '</div>');
    }
    if (info.note) {
      parts.push('<p class="setting-hint">' + esc(info.note) + '</p>');
    }

    const lastSyncText = info.last_sync_unix
      ? fmtDate(info.last_sync_unix) + (info.last_direction ? ' · ' + directionLabel(info.last_direction) : '')
      : tx('cs_status_never');
    const savePathText = info.resolved_save_path || tx('cs_save_path_none');

    parts.push(
      '<div class="cs-meta-grid">' +
        '<div class="cs-meta-item">' +
          '<span class="tele-label">' + esc(tx('cs_last_sync')) + '</span>' +
          '<strong class="cs-meta-value">' + esc(lastSyncText) + '</strong>' +
        '</div>' +
        '<div class="cs-meta-item">' +
          '<span class="tele-label">' + esc(tx('cs_save_path')) + '</span>' +
          '<strong class="cs-meta-value">' + esc(savePathText) + '</strong>' +
        '</div>' +
      '</div>'
    );

    parts.push(
      '<div class="cs-path-form">' +
        '<input id="gd-cs-custom-path" type="text" value="' + esc(info.custom_save_path || '') + '" placeholder="' + esc(tx('cs_custom_path_ph')) + '" autocomplete="off">' +
        '<button id="gd-cs-path-osk" type="button" class="btn-ghost osk-trigger" aria-label="' + esc(tx('cs_osk_path')) + '">⌨</button>' +
        '<button id="gd-cs-path-save" type="button" class="btn-glass">' + esc(tx('cs_save_path_btn')) + '</button>' +
        (info.custom_save_path ? '<button id="gd-cs-path-clear" type="button" class="btn-ghost">' + esc(tx('cs_clear_path_btn')) + '</button>' : '') +
      '</div>'
    );

    const backups = Array.isArray(info.backups) ? [...info.backups].reverse() : [];
    const backupRows = backups.length
      ? backups.map((b) => (
          '<div class="cs-backup-row">' +
            '<div class="cs-backup-info">' +
              '<strong>' + esc(fmtDate(b.created_unix)) + '</strong>' +
              '<span>' + esc(b.reason) + ' · ' + esc(tx('cs_files_count', { n: b.file_count })) + ' · ' + esc(fmtBytes(b.total_bytes)) + '</span>' +
            '</div>' +
            '<button type="button" class="btn-glass cs-restore-btn" data-backup-id="' + esc(b.id) + '">' + esc(tx('cs_restore')) + '</button>' +
          '</div>'
        )).join('')
      : '<p class="setting-hint">' + esc(tx('cs_backups_empty')) + '</p>';

    parts.push(
      '<div class="cs-backups">' +
        '<details>' +
          '<summary>' + esc(tx('cs_backups_title', { n: backups.length })) + '</summary>' +
          '<div class="cs-backup-list">' + backupRows + '</div>' +
        '</details>' +
      '</div>'
    );

    body.innerHTML = parts.join('');

    document.getElementById('gd-cs-enabled')?.addEventListener('change', async (e) => {
      if (!invoke || !currentGame) return;
      const enabled = !!e.target.checked;
      try {
        currentInfo = await invoke('cloud_saves_set_enabled', { id: currentGame.id, enabled });
        notify(tx(enabled ? 'cs_enabled_toast' : 'cs_disabled_toast'));
        renderCard();
      } catch (err) {
        notify(String(err));
        e.target.checked = !enabled;
      }
    });

    document.getElementById('gd-cs-path-save')?.addEventListener('click', async () => {
      if (!invoke || !currentGame) return;
      const val = document.getElementById('gd-cs-custom-path')?.value?.trim() || null;
      try {
        currentInfo = await invoke('cloud_saves_set_path', {
          id: currentGame.id,
          customPath: val,
          gogDirname: null,
        });
        notify(tx('cs_path_saved'));
        renderCard();
      } catch (err) {
        notify(String(err));
      }
    });

    document.getElementById('gd-cs-path-clear')?.addEventListener('click', async () => {
      if (!invoke || !currentGame) return;
      try {
        currentInfo = await invoke('cloud_saves_set_path', {
          id: currentGame.id,
          customPath: null,
          gogDirname: null,
        });
        notify(tx('cs_path_saved'));
        renderCard();
      } catch (err) {
        notify(String(err));
      }
    });

    document.getElementById('gd-cs-path-osk')?.addEventListener('click', () => {
      const input = document.getElementById('gd-cs-custom-path');
      if (input && typeof openOskForInput === 'function') {
        openOskForInput(input);
      } else if (input) {
        input.focus();
      }
    });

    body.querySelectorAll('.cs-restore-btn').forEach((btn) => {
      btn.addEventListener('click', async () => {
        if (!invoke || !currentGame) return;
        const backupId = btn.dataset.backupId;
        if (!backupId) return;
        if (!window.confirm(tx('cs_restore_confirm'))) return;
        try {
          currentInfo = await invoke('cloud_saves_restore_backup', {
            id: currentGame.id,
            backupId,
          });
          notify(tx('cs_restored'));
          renderCard();
        } catch (err) {
          notify(String(err));
        }
      });
    });
  }

  async function refreshDetail(item) {
    currentGame = item || null;
    currentInfo = null;
    if (!item || !['steam', 'epic', 'gog'].includes(item.store)) {
      renderCard();
      return;
    }
    if (!invoke) {
      currentInfo = {
        game_id: item.id,
        store: item.store,
        supported: true,
        steam_managed: item.store === 'steam',
        tool_ready: true,
        signed_in: true,
        enabled: true,
        status: item.store === 'steam' ? 'steam_managed' : 'never_synced',
        backups: [],
      };
      renderCard();
      return;
    }
    try {
      const info = await invoke('cloud_saves_status', { id: item.id });
      if (currentGame?.id === item.id) {
        currentInfo = info;
        renderCard();
      }
    } catch {
      if (currentGame?.id === item.id) renderCard();
    }
  }

  async function triggerSync(resolution = null) {
    if (!invoke || !currentGame || syncing) return;
    syncing = true;
    renderCard();
    try {
      const resp = await invoke('cloud_saves_sync', {
        id: currentGame.id,
        resolution,
      });
      currentInfo = resp.info;
      const out = resp.outcome;
      if (out?.outcome === 'synced' || out?.outcome === 'up_to_date') {
        notify(out.message);
      } else if (out?.outcome === 'error') {
        notify(out.message);
      } else if (out?.outcome === 'conflict') {
        openConflictModal({
          id: currentGame.id,
          title: currentGame.title,
          phase: 'manual',
          conflict: out.conflict,
        });
      }
    } catch (err) {
      notify(String(err));
    } finally {
      syncing = false;
      renderCard();
    }
  }

  function openConflictModal(payload) {
    const modal = document.getElementById('cloud-conflict-modal');
    if (!modal || !payload?.conflict) return;
    activeConflict = payload;
    const c = payload.conflict;

    const titleEl = document.getElementById('cs-conflict-title');
    const subEl = document.getElementById('cs-conflict-sub');
    const reasonEl = document.getElementById('cs-conflict-reason');
    const localEl = document.getElementById('cs-conflict-local-info');
    const cloudEl = document.getElementById('cs-conflict-cloud-info');
    const skipBtn = document.getElementById('cs-conflict-skip');

    if (titleEl) titleEl.textContent = tx('cs_conflict_title');
    if (subEl) {
      const phaseKey =
        payload.phase === 'before_launch'
          ? 'cs_conflict_phase_before_launch'
          : payload.phase === 'after_exit'
            ? 'cs_conflict_phase_after_exit'
            : 'cs_conflict_phase_manual';
      subEl.textContent = tx(phaseKey, { title: payload.title || payload.id });
    }
    if (reasonEl) reasonEl.textContent = c.reason || '';
    if (localEl) {
      localEl.textContent =
        fmtDate(c.local_modified_unix) + ' · ' + tx('cs_files_count', { n: c.local_file_count || 0 }) + ' (' + fmtBytes(c.local_size_bytes || 0) + ')';
    }
    if (cloudEl) {
      cloudEl.textContent = fmtDate(c.remote_modified_unix);
    }
    if (skipBtn) {
      skipBtn.textContent = payload.phase === 'before_launch' ? tx('cs_skip_launch') : tx('cs_skip_sync');
    }

    modal.hidden = false;
    document.getElementById('cs-conflict-use-cloud')?.focus();
  }

  function closeConflictModal() {
    const modal = document.getElementById('cloud-conflict-modal');
    if (modal) modal.hidden = true;
    activeConflict = null;
  }

  async function resolveConflictChoice(choice) {
    const ctx = activeConflict;
    closeConflictModal();
    if (!ctx || !invoke) return;
    if (choice === 'cancel') return;

    if (choice === 'skip') {
      if (ctx.phase === 'before_launch') {
        try {
          const msg = await invoke('launch_game', { id: ctx.id, skipCloudSync: true });
          notify(msg);
        } catch (err) {
          notify(String(err));
        }
      }
      return;
    }

    try {
      const resp = await invoke('cloud_saves_sync', {
        id: ctx.id,
        resolution: choice,
      });
      if (currentGame?.id === ctx.id) {
        currentInfo = resp.info;
        renderCard();
      }
      if (resp.outcome?.message) notify(resp.outcome.message);
      if (ctx.phase === 'before_launch' && resp.outcome?.outcome !== 'error') {
        const msg = await invoke('launch_game', { id: ctx.id, skipCloudSync: true });
        notify(msg);
      }
    } catch (err) {
      notify(String(err));
    }
  }

  function bindStaticHandlers() {
    document.getElementById('gd-cs-sync')?.addEventListener('click', () => triggerSync(null));
    document.getElementById('gd-cs-resolve')?.addEventListener('click', () => {
      if (currentGame && currentInfo?.pending_conflict) {
        openConflictModal({
          id: currentGame.id,
          title: currentGame.title,
          phase: currentInfo.pending_conflict.phase || 'manual',
          conflict: currentInfo.pending_conflict,
        });
      }
    });

    document.getElementById('cs-conflict-use-cloud')?.addEventListener('click', () => resolveConflictChoice('use_cloud'));
    document.getElementById('cs-conflict-keep-local')?.addEventListener('click', () => resolveConflictChoice('keep_local'));
    document.getElementById('cs-conflict-skip')?.addEventListener('click', () => resolveConflictChoice('skip'));
    document.getElementById('cs-conflict-cancel')?.addEventListener('click', () => resolveConflictChoice('cancel'));

    document.addEventListener('keydown', (e) => {
      const modal = document.getElementById('cloud-conflict-modal');
      if (!modal || modal.hidden) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        closeConflictModal();
      }
    });

    if (listen) {
      listen('cloud-saves-conflict', (event) => {
        const payload = event.payload;
        if (payload?.conflict) openConflictModal(payload);
        if (currentGame && payload?.id === currentGame.id) {
          refreshDetail(currentGame);
        }
      });
      listen('cloud-saves-updated', (event) => {
        const payload = event.payload;
        if (!payload) return;
        if (payload.error) {
          notify((payload.title || 'Cloud saves') + ': ' + payload.error);
        } else if (payload.phase === 'after_exit' && payload.message) {
          notify((payload.title || '') + ': ' + payload.message);
        }
        if (currentGame && payload.id === currentGame.id) {
          refreshDetail(currentGame);
        }
      });
    }
  }

  bindStaticHandlers();

  window.OmniCloudSaves = {
    refreshDetail,
    openConflictModal,
    closeConflictModal,
  };
})();
