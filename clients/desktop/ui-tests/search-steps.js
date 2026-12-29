const checkStatus = async (traffic) => {
  const { strings } = appApi;
  appApi.statusShown = appBindings.showStatus();
  await appApi.statusShown;
  const text = (id) => document.getElementById(id).textContent;
  const [, received] = text('status-traffic').match(/(?<received>\d[\d.,]*)\s/u) ?? [];
  if (
    traffic
      ? !received || !(Number.parseFloat(received.replace(',', '.')) > 0)
      : text('status-traffic') !== strings['statusbar.noTraffic']
  ) {
    throw new Error(`status bar traffic: ${text('status-traffic')}`);
  }
  if (!text('status-messages') || text('status-messages') === strings['statusbar.noMessages']) {
    throw new Error(`status bar messages: ${text('status-messages')}`);
  }
  // At the window's minimum width the items wrap instead of running off the bar.
  const bar = document.getElementById('statusbar');
  const width = document.body.style.width;
  document.body.style.width = '400px';
  const overflows = bar.scrollWidth > bar.clientWidth;
  document.body.style.width = width;
  if (overflows) {
    throw new Error('status bar overflows at 400 px');
  }
};
// Without a network the search asks to connect, explains it with details and offers the Network
// area. An own-only loopback sample is empty because the active identity is excluded. With another
// published identity, its card opens the profile and Back returns to the same list. The profile has
// no place, so filtering by Berlin finds nobody.
const shown = (id) => !document.getElementById(id).hidden;
const searchFailures = () => document.getElementById('search-failures').textContent;
// The published profile is 180 cm tall: bounds are inclusive and a reversed range is never sent.
const checkHeightFilter = async () => {
  if (!shown('search-height')) {
    throw new Error('height filter not offered');
  }
  const [min, max] = [byId('search-height-min'), byId('search-height-max')];
  const search = async (from, to) => {
    [min.value, max.value] = [from, to];
    byId('run-search').click();
    await appApi.searchDone;
    return byId('search-status').textContent;
  };
  const before = byId('search-status').textContent;
  if (
    (await search('190', '170')) !== before ||
    max.validationMessage !== appApi.strings['search.rangeReversed']
  ) {
    throw new Error(`reversed height range: ${max.validationMessage}`);
  }
  const within = await search('180', '180');
  if (within !== `${appApi.strings['search.results']} 1`) {
    throw new Error(`height search: ${within}`);
  }
  const above = await search('181', '');
  if (above !== appApi.strings['search.empty']) {
    throw new Error(`height search above: ${above}`);
  }
  await search('', '');
};
const checkEmployerMode = async (choice, company, resultPeers, publishedPeer, fixture) => {
  const [mode, text, count] = fixture;
  choice.value = mode;
  choice.dispatchEvent(new Event('change'));
  await nativeListChecks.fillEmployerFilter(mode, text, company);
  if (choice.value !== mode) {
    throw new Error(`Employer mode unavailable: ${mode}`);
  }
  const previousSearch = appApi.searchDone;
  byId('run-search').click();
  const currentSearch = appApi.searchDone;
  if (!currentSearch || currentSearch === previousSearch) {
    throw new Error(`Employer mode ${mode} did not start a search`);
  }
  await smoke.waitForSignal(`employer mode ${mode} results`, currentSearch);
  const peers = resultPeers();
  if (peers.length !== count || (count === 1 && peers[0] !== publishedPeer)) {
    throw new Error(
      `Employer mode ${mode} returned unexpected profiles: ${peers.join(', ')}; ` +
        byId('search-status').textContent,
    );
  }
};
const checkEmployerFilter = async () => {
  const filters = byId('search-more');
  const wasOpen = filters.open;
  filters.open = true;
  const choice = byId('search-employer');
  const company = byId('search-company');
  const notice = document.querySelector('[data-i18n="search.employerNotice"]');
  const resultPeers = () =>
    [...document.querySelectorAll('#search-results [data-peer-id]')].map((row) =>
      row.getAttribute('data-peer-id'),
    );
  const [publishedPeer] = resultPeers();
  if (!publishedPeer) {
    throw new Error('Employer filter fixture was not found');
  }
  if (
    !notice?.getClientRects().length ||
    notice.textContent !== appApi.strings['search.employerNotice']
  ) {
    throw new Error('Local-only employer visibility notice is missing');
  }
  try {
    for (const [mode, text, count] of [
      ['any', 'Unlisted employer', 1],
      ['same', ' acme  corp ', 1],
      ['same', 'Unlisted employer', 0],
      ['exclude', 'Another, Inc\nACME CORP', 0],
      ['exclude', '', 1],
    ]) {
      await checkEmployerMode(choice, company, resultPeers, publishedPeer, [mode, text, count]);
    }
  } finally {
    const items = byId('search-company-items');
    const count = items.children.length;
    for (let index = 0; index < count; index++) {
      items.querySelector('button')?.click();
    }
    choice.value = 'any';
    choice.dispatchEvent(new Event('change'));
    company.value = '';
    filters.open = wasOpen;
  }
};
// The published profile states smoking only: its value matches, another or an empty field does not.
const checkHabitFilters = async () => {
  const search = async (id, value) => {
    byId(id).value = value;
    byId('run-search').click();
    await appApi.searchDone;
    const status = byId('search-status').textContent;
    byId(id).value = '0';
    return status;
  };
  for (const [id, value, expected] of [
    ['search-smoking', '10', `${appApi.strings['search.results']} 1`],
    ['search-smoking', '20', appApi.strings['search.empty']],
    ['search-pets', '2', appApi.strings['search.empty']],
  ]) {
    const status = await search(id, value);
    if (status !== expected) {
      throw new Error(`${id}=${value}: ${status}`);
    }
  }
  for (const key of ['smoking', 'drinking', 'tattoos', 'marital_status', 'pets']) {
    if (!byId(`search-${key}`)) {
      throw new Error(`${key} filter not offered`);
    }
  }
};
// The published profile seeks a woman of 30 to 60 and is the woman born in February 1990 who
// searches; in February her age is not exact, so the search is refused with what to fix.
const checkMutualFilter = async () => {
  if (!shown('search-mutual-row')) {
    throw new Error('mutual search not offered');
  }
  byId('search-mutual').checked = true;
  byId('run-search').click();
  await appApi.searchDone;
  byId('search-mutual').checked = false;
  if (new Date().getUTCMonth() === 1) {
    if (byId('search-error-text').textContent !== appApi.strings['search.mutualUnavailable']) {
      throw new Error(`mutual search refusal: ${byId('search-error-text').textContent}`);
    }
    return;
  }
  const status = byId('search-status').textContent;
  if (status !== `${appApi.strings['search.results']} 1`) {
    throw new Error(`mutual search: ${status}`);
  }
};
searchOnLoopback = (() => {
  const checkRecoveryActions = async (code, partial = false) => {
    const offline = code === 'notConnected' || code === 'providerConnection';
    await appBindings.runSearch((command) => {
      if (['contact_names', 'place_countries'].includes(command)) {
        return Promise.resolve([]);
      }
      if (partial) {
        return Promise.resolve({
          profiles: [],
          offered: [],
          filters: {},
          partial: true,
          failures: [],
        });
      }
      return Promise.reject(code);
    });
    let expected = 'search.error';
    if (partial) {
      expected = 'search.partialError';
    } else if (offline) {
      expected = 'search.offline';
    }
    const details =
      {
        notConnected: 'search.notConnected',
        providerConnection: 'search.failure.providerConnection',
      }[code] || expected;
    if (
      !shown('search-error') ||
      byId('search-error-text').textContent !== appApi.strings[expected] ||
      shown('search-retry') === offline ||
      shown('search-open-network') !== offline ||
      (!partial && searchFailures() !== appApi.strings[details])
    ) {
      throw new Error(searchRecoveryFailure(code, partial, expected));
    }
  };
  const checkDisconnectedSearch = async (status) => {
    if (
      status !== appApi.strings['search.notConnected'] ||
      !shown('search-error') ||
      !shown('search-open-network') ||
      shown('search-retry') ||
      searchFailures() !== appApi.strings['search.notConnected']
    ) {
      throw new Error(`search without a network: ${status}, details ${searchFailures()}`);
    }
    await smoke.shot('search-not-connected');
    await checkRecoveryActions('unexpected error from fixture 192.0.2.1:1234');
    await checkRecoveryActions('providerConnection');
    await checkRecoveryActions('', true);
    for (const kind of ['discovery', 'providerConnection', 'providerInfo']) {
      const expected = appApi.strings[`search.failure.${kind}`];
      await appBindings.runSearch((command) =>
        Promise.resolve(
          ['contact_names', 'place_countries'].includes(command)
            ? []
            : {
                profiles: [],
                offered: [],
                filters: {},
                partial: true,
                failures: [{ kind }, { kind: 'noNodes' }],
              },
        ),
      );
      if (
        shown('search-empty') ||
        !shown('search-error') ||
        !shown('search-retry') ||
        searchFailures() !== expected ||
        byId('search-error-text').textContent !== appApi.strings['search.failure.noNodes']
      ) {
        throw new Error(`Search details did not identify ${kind}`);
      }
      document.querySelector('#search-error details').open = true;
      await identityChecks.checkCopy('copy-search-details', expected);
    }
    await checkRecoveryActions('notConnected');
    await openArea('chats-area');
    await appApi.chatsDone;
    if (
      document.getElementById('chats-status').textContent !== appApi.strings['chats.notConnected']
    ) {
      throw new Error('Chats showed a fresh empty list without a network');
    }
    await smoke.shot('chats-not-connected');
  };
  const checkSearchResult = async (status) => {
    const peers = [...document.querySelectorAll('#search-results [data-peer-id]')].map(
      (item) => item.dataset.peerId,
    );
    if (
      status !== `${appApi.strings['search.results']} 1` ||
      shown('search-error') ||
      shown('search-empty') ||
      !shown('search-again') ||
      !shown('search-filters') ||
      peers.length !== 1 ||
      peers[0] === document.getElementById('peer-id').textContent
    ) {
      throw new Error(`loopback search: ${status}, peers ${peers}, failures ${searchFailures()}`);
    }
    await smoke.checkSearchResultLabel(peers[0]);
    await smoke.shot('search-results');
    document.getElementById('result-1').click();
    if (
      shown('search-main') ||
      !shown('profile-view') ||
      document.activeElement.id !== 'view-back' ||
      !document.getElementById('view-title').textContent
    ) {
      throw new Error('the result card did not open the profile');
    }
    await smoke.shot('search-profile');
    await smoke.checkSafetyNumber();
    await smoke.shot('search-safety');
    document.getElementById('view-back').click();
    if (
      !shown('search-main') ||
      shown('profile-view') ||
      document.activeElement.id !== 'result-1' ||
      document.querySelectorAll('#search-results [data-peer-id]').length !== 1
    ) {
      throw new Error('Back did not return to the same results');
    }
  };
  const checkSearchFilters = async () => {
    await checkStatus(true);
    await smoke.shot('statusbar');
    await checkHeightFilter();
    await checkEmployerFilter();
    await checkHabitFilters();
    await checkMutualFilter();
    if (document.getElementById('search-place-row').hidden) {
      throw new Error('place filter not offered');
    }
    await pickPlace('search');
    document.getElementById('run-search').click();
    await appApi.searchDone;
    const placed = document.getElementById('search-status').textContent;
    if (placed !== appApi.strings['search.empty'] || !shown('search-empty')) {
      throw new Error(`place search: ${placed}`);
    }
    await smoke.shot('search-empty');
    document.getElementById('search-country').value = '';
    document.getElementById('search-country').dispatchEvent(new Event('input', { bubbles: true }));
  };
  return async (connected, checkFilters = connected, selfOnly = false) => {
    await checkStatus(false);
    await openArea('search-area');
    document.getElementById('run-search').click();
    await appApi.searchDone;
    const status = document.getElementById('search-status').textContent;
    if (!connected) {
      return checkDisconnectedSearch(status);
    }
    if (selfOnly) {
      if (
        status !== appApi.strings['search.empty'] ||
        shown('search-error') ||
        !shown('search-empty') ||
        document.querySelector('#search-results [data-peer-id]')
      ) {
        throw new Error(`own identity was not excluded: ${status}`);
      }
      return;
    }
    await checkSearchResult(status);
    if (checkFilters) {
      await checkSearchFilters();
    }
  };
})();
searchWithoutProvider = async () => {
  await appApi.connectionShown;
  if (connection() !== 'connected') {
    throw new Error('Store-only node did not connect');
  }
  await openArea('search-area');
  const previous = appApi.searchDone;
  byId('run-search').click();
  const search = appApi.searchDone;
  if (!search || search === previous) {
    throw new Error('Store-only search did not start');
  }
  await search;
  if (
    !shown('search-error') ||
    !shown('search-retry') ||
    shown('search-empty') ||
    shown('search-filters') ||
    byId('search-error-text').textContent !== appApi.strings['search.failure.noNodes']
  ) {
    throw new Error('Store-only search did not report unavailable search');
  }
  const expected = appApi.strings['search.failure.missingSearchRole'];
  if (searchFailures() !== expected) {
    throw new Error('Search details did not identify the missing role');
  }
  document.querySelector('#search-error details').open = true;
  await identityChecks.checkCopy('copy-search-details', expected);
};

// The fixture forged the signature of the published profile in the node's index: the search drops
// it and explains the forged reply under Details instead of showing a person.
searchForged = async () => {
  await openArea('search-area');
  document.getElementById('run-search').click();
  await appApi.searchDone;
  if (
    document.querySelectorAll('#search-results [data-peer-id]').length > 0 ||
    !shown('search-error') ||
    !searchFailures().split('\n').includes(appApi.strings['search.failure.invalid'])
  ) {
    throw new Error(
      `forged search: ${document.getElementById('search-status').textContent}, ` +
        `failures ${searchFailures()}`,
    );
  }
  document.querySelector('#search-error details').open = true;
  await smoke.shot('search-error');
};
