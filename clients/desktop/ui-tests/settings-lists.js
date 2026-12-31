(() => {
  const deferred = () => {
    const gate = {};
    gate.promise = new Promise((resolve, reject) => Object.assign(gate, { resolve, reject }));
    return gate;
  };
  const beginRefresh = (value, row, gate) => {
    const started = deferred();
    appApi.renderSettingsRows('blocked', [value], row, String, () => {
      started.resolve();
      return gate.promise;
    });
    const refresh = document.getElementById('settings-blocked-refresh');
    refresh.click();
    return { refresh, started: started.promise, done: appApi.settingsCollectionRefreshed };
  };
  const checkRefreshEpoch = async (outcome, row, check) => {
    const oldGate = deferred();
    const newGate = deferred();
    const old = beginRefresh('old', row, oldGate);
    const settled = old.done.then(
      () => check(outcome === 'resolve', 'Unexpected stale refresh success'),
      () => check(outcome === 'reject', 'Unexpected stale refresh failure'),
    );
    let current;
    const ready = smoke.timedChecks({
      collectionOldReloadStarted: () => old.started,
      collectionCurrentReloadStarted: () => current.started,
      collectionStaleReloadCompleted: () => settled,
      collectionCurrentReloadCompleted: () => current.done,
      collectionReloadCleanup: () => Promise.allSettled([settled, current?.done]),
    });
    try {
      await ready.collectionOldReloadStarted();
      appBindings.identityGeneration += 1;
      document.dispatchEvent(new Event('dyapp:identity-change'));
      current = beginRefresh('new', row, newGate);
      await ready.collectionCurrentReloadStarted();
      check(current.refresh.disabled, 'New collection refresh is not pending');
      if (outcome === 'resolve') {
        oldGate.resolve();
      } else {
        oldGate.reject(new Error('stale reload failure'));
      }
      await ready.collectionStaleReloadCompleted();
      check(current.refresh.disabled, 'stale refresh reenabled new view');
      check(
        document.getElementById('blocked-list').textContent === 'new',
        'Stale refresh changed rows',
      );
      newGate.resolve();
      await ready.collectionCurrentReloadCompleted();
      check(!current.refresh.disabled, 'Current collection refresh stayed disabled');
    } finally {
      oldGate.resolve();
      newGate.resolve();
      await ready.collectionReloadCleanup();
    }
  };
  const checkRefreshOwner = async (row, check) => {
    const generation = appBindings.identityGeneration;
    try {
      openSettings('blocked');
      for (const outcome of ['resolve', 'reject']) {
        await checkRefreshEpoch(outcome, row, check);
      }
    } finally {
      appBindings.identityGeneration = generation;
      document.dispatchEvent(new Event('dyapp:identity-change'));
    }
  };
  const checkCollectionFocus = (name, list, previous, next, check) => {
    assertCollectionBadge(name, 65, check);
    check(
      list.children.length === 1 && next.disabled && document.activeElement === previous,
      `Last ${name} collection page lost focus: ${JSON.stringify({
        rows: list.children.length,
        nextDisabled: next.disabled,
        previousDisabled: previous.disabled,
        active: document.activeElement?.id || document.activeElement?.tagName,
        focused: document.hasFocus(),
        hidden: previous.closest('[hidden]')?.id,
      })}`,
    );
  };
  const checkCollectionSemantics = (list, check) => {
    check(list.closest('table').getAttribute('role') === 'table', 'Collection table role lost');
    check(list.getAttribute('role') === 'rowgroup', 'Collection row group role lost');
    for (const row of list.children) {
      check(row.getAttribute('role') === 'row', 'Collection row role lost');
      for (const cell of row.children) {
        check(cell.getAttribute('role') === 'cell', 'Collection cell role lost');
      }
    }
  };
  const checkPageLabels = (name, items, row, reload, search, check) => {
    const russian = document.documentElement.lang === 'ru';
    const status = document.getElementById(`settings-${name}-status`);
    for (const count of [1, 2]) {
      appApi.renderSettingsRows(name, items.slice(0, count), row, String, reload);
      search.value = '';
      search.dispatchEvent(new Event('input', { bubbles: true }));
      const expected = russian
        ? `Страница 1 из 1 · записей: ${count}`
        : `Page 1 of 1 · Entries: ${count}`;
      check(status.textContent === expected, `Wrong ${name} page label`);
    }
  };
  const assertCollectionBadge = (name, value, check) => {
    const button = document.querySelector(`[data-settings-open="${name}"]`);
    const badge = button.querySelector('.settings-count');
    const expected = value === null ? '?' : new Intl.NumberFormat(appApi.locale).format(value);
    const single = expected.length === 1;
    const bounds = badge.getBoundingClientRect();
    check(
      badge.classList.contains('badge') &&
        badge.classList.contains('single') === single &&
        badge.textContent === expected,
      `Wrong ${name} badge for ${value}`,
    );
    const accessibleTotal =
      value === null ? appApi.strings['settings.collection.totalUnknown'] : expected;
    check(
      button.getAttribute('aria-label') ===
        `${appApi.strings[button.dataset.i18n]}: ${accessibleTotal}`,
      `Wrong ${name} accessible total for ${value}`,
    );
    check(
      bounds.width >= 20 &&
        bounds.height >= 20 &&
        (!single || Math.abs(bounds.width - bounds.height) <= 0.5) &&
        badge.scrollWidth <= badge.clientWidth &&
        badge.scrollHeight <= badge.clientHeight,
      `Clipped ${name} badge for ${value}`,
    );
  };
  const checkCollectionBadgeNegativeControls = (name, check) => {
    const button = document.querySelector(`[data-settings-open="${name}"]`);
    const badge = button.querySelector('.settings-count');
    badge.classList.remove('badge');
    let rejected = false;
    try {
      assertCollectionBadge(name, null, check);
    } catch {
      rejected = true;
    }
    badge.classList.add('badge');
    check(rejected, 'Plain unbadged count passed its negative control');
    const label = button.getAttribute('aria-label');
    button.removeAttribute('aria-label');
    rejected = false;
    try {
      assertCollectionBadge(name, null, check);
    } catch {
      rejected = true;
    }
    button.setAttribute('aria-label', label);
    check(rejected, 'Missing unknown semantics passed its negative control');
  };
  const checkCollectionBadgeOracle = (name, row, check) => {
    for (const value of [0, 1, 2, 9, 10, 65, 1000, null]) {
      const items =
        value === null
          ? null
          : Array.from({ length: value }, (_, index) => `count-${String(index).padStart(4, '0')}`);
      appApi.renderSettingsRows(name, items, row, String, () => {
        // Row decorations are optional for count-badge fixtures.
      });
      assertCollectionBadge(name, value, check);
    }
    checkCollectionBadgeNegativeControls(name, check);
  };
  const checkCollectionSearchAndRefresh = async (
    name,
    items,
    row,
    reload,
    search,
    list,
    selected,
    previous,
    next,
    refreshCount,
    check,
  ) => {
    search.value = 'ENTRY-064';
    search.dispatchEvent(new Event('input', { bubbles: true }));
    check(
      list.children.length === 1 && previous.disabled && next.disabled,
      'Search did not reset page',
    );
    assertCollectionBadge(name, 65, check);
    list.querySelector('button').click();
    check(selected() === 64, 'Filtered action targeted wrong item');
    if (!appApi.pseudoLocale) {
      checkPageLabels(name, items, row, reload, search, check);
    }
    search.value = 'missing';
    search.dispatchEvent(new Event('input', { bubbles: true }));
    check(list.children.length === 0, 'Empty search retained rows');
    document.getElementById(`settings-${name}-refresh`).click();
    await appApi.settingsCollectionRefreshed;
    check(refreshCount() === 1, 'Collection Refresh did not invoke loader');
    appApi.renderSettingsRows(name, null, row, String, reload);
    check(
      document.getElementById(`settings-${name}-status`).textContent ===
        appApi.strings['settings.collection.failed'],
      'Read error is not visible on list',
    );
  };
  const checkSettingsCollection = async (name, id, items, row, selected, check) => {
    await documentFocused();
    openSettings(name);
    let refreshes = 0;
    const reload = async () => {
      refreshes += 1;
    };
    appApi.renderSettingsRows(name, items, row, String, reload);
    const list = document.getElementById(id);
    const search = document.getElementById(`settings-${name}-search`);
    list.closest('.card').hidden = false; // The fixture supplies data even for unpublished Devices.
    const previous = document.getElementById(`settings-${name}-previous`);
    const next = document.getElementById(`settings-${name}-next`);
    check(
      list.children.length === 32 && previous.disabled && !next.disabled,
      'Collection first page unbounded',
    );
    check(
      document.querySelector(`[data-settings-open="${name}"] .settings-count`).textContent === '65',
      'Collection count is not total',
    );
    checkCollectionSemantics(list, check);
    next.focus();
    next.click();
    next.click();
    checkCollectionFocus(name, list, previous, next, check);
    list.querySelector('button').click();
    check(selected() === 64, 'Paged action targeted wrong item');
    previous.click();
    check(list.children.length === 32, 'Previous page did not render');
    await checkCollectionSearchAndRefresh(
      name,
      items,
      row,
      reload,
      search,
      list,
      selected,
      previous,
      next,
      () => refreshes,
      check,
    );
  };
  const checkPrivacyManual = async () => {
    openSettings('privacy');
    const before = await smoke.waitForSignal('privacy settings', invokeTest('privacy_settings'));
    const previous = appApi.privacyManualOpened;
    const link = document.getElementById('settings-privacy-manual');
    if (previous !== undefined || link.textContent !== appApi.strings['settings.privacy.manual']) {
      throw new Error('Privacy manual opened without a click or has the wrong label');
    }
    link.click();
    const completion = appApi.privacyManualOpened;
    if (!completion || completion === previous) {
      throw new Error('Privacy manual did not dispatch');
    }
    const destination = await smoke.waitForSignal('privacy manual URL', completion);
    const manual = appApi.locale === 'ru' ? 'privacy.ru.md' : 'privacy.md';
    if (destination !== `https://github.com/abbat/dyapp/blob/main/docs/manuals/${manual}`) {
      throw new Error('Privacy manual opened the wrong destination');
    }
    const after = await smoke.waitForSignal('privacy readback', invokeTest('privacy_settings'));
    if (JSON.stringify(after) !== JSON.stringify(before)) {
      throw new Error('Privacy settings changed');
    }
    const invalid = invokeTest('open_privacy_manual', { language: 'https://example.invalid' }).then(
      () => false,
      (error) => String(error) === 'unsupported privacy manual language',
    );
    if (!(await smoke.waitForSignal('invalid privacy language', invalid))) {
      throw new Error('Native opener accepted an invalid language');
    }
  };

  smoke.checkModerationHints = async () => {
    await openArea('settings');
    await Promise.all([appApi.devicesShown, appApi.blockedShown, appApi.passedShown]);
    await checkPrivacyManual();
    for (const name of ['blocked', 'passed']) {
      openSettings(name);
      await smoke.shot(`settings-${name}`);
    }
  };
  smoke.checkSettingsLists = async () => {
    await smoke.checkUpdates();
    await smoke.checkReactions();
    await smoke.checkModerationHints();
    const check = (ok, reason) => {
      if (!ok) {
        throw new Error(reason);
      }
    };
    const ids = {
      identities: 'settings-identities',
      devices: 'devices-list',
      blocked: 'blocked-list',
      passed: 'passed-list',
    };
    const items = Array.from(
      { length: 65 },
      (_, index) => `entry-${String(index).padStart(3, '0')}`,
    );
    const availability = Object.values(ids)
      .map((id) => document.getElementById(id).closest('.card'))
      .map((card) => [card, card.hidden]);
    let selected = null;
    const row = (item, index) => {
      const tr = document.createElement('tr');
      const td = document.createElement('td');
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = item;
      button.addEventListener('click', () => {
        selected = index;
      });
      td.append(button);
      tr.append(td);
      return tr;
    };
    try {
      for (const [name, id] of Object.entries(ids)) {
        const selectedAtStart = selected;
        await checkSettingsCollection(name, id, items, row, () => selectedAtStart, check);
        checkCollectionBadgeOracle(name, row, check);
      }
      await checkRefreshOwner(row, check);
    } finally {
      for (const [card, hidden] of availability) {
        card.hidden = hidden;
      }
      document.dispatchEvent(new Event('dyapp:identity-change'));
    }
  };
})();
