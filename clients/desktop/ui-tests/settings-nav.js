(() => {
  const checkPreferenceSwitches = (check) => {
    for (const id of [
      'send-views',
      'send-read-receipts',
      'send-typing',
      'message-notifications',
      'tray-show',
      'tray-close',
    ]) {
      const input = document.getElementById(id);
      check(
        input.getAttribute('role') === 'switch' && input.classList.contains('switch'),
        'Immediate preference lacks switch semantics',
      );
    }
  };
  smoke.checkAccountSettingsLanguage = () => {
    if (appApi.pseudoLocale) {
      return;
    }
    const expectedAccount = appApi.locale === 'ru' ? 'Аккаунт' : 'Account';
    const entry = document.querySelector('#settings-root [data-settings-open="account"]');
    if (
      !(entry instanceof HTMLButtonElement) ||
      entry.getClientRects().length === 0 ||
      entry.textContent?.trim() !== expectedAccount
    ) {
      throw new Error('Settings Account entry uses the wrong language');
    }
    entry.click();
    const heading = document.querySelector('[data-settings-pane="account"]:not([hidden]) h2');
    if (!heading?.getClientRects().length || heading.textContent !== expectedAccount) {
      throw new Error('Settings Account destination uses the wrong language');
    }
  };
  smoke.checkAboutReportProblem = async (check) => {
    appApi.openSettingsPane('about');
    await smoke.waitForSignal('About version', appApi.versionShown);
    const version = await smoke.waitForSignal('App version', invokeTest('app_version'));
    const expectedVersion = appApi.strings['settings.version'].replace('{version}', version);
    check(
      typeof version === 'string' &&
        /^\d+\.\d+\.\d+/u.test(version) &&
        document.getElementById('settings-version').textContent === expectedVersion,
      'About lacks the localized app version',
    );
    const report = document.getElementById('settings-report-problem');
    check(
      report.getClientRects().length > 0 &&
        report.textContent === appApi.strings['settings.reportProblem'],
      'About report action is missing',
    );
    const previous = appApi.reportProblemOpened;
    report.click();
    const completion = appApi.reportProblemOpened;
    check(completion && completion !== previous, 'About report action did not dispatch');
    const destination = await smoke.waitForSignal('About report URL', completion);
    check(
      destination === 'https://github.com/abbat/dyapp/issues/new/choose',
      'About report action opened the wrong destination',
    );
  };
  const checkSettingsCategoryOrder = (root, check) => {
    const firstTwo = [...root.querySelectorAll(':scope > button')].slice(0, 2);
    check(
      firstTwo.map((button) => button.dataset.settingsOpen).join() === 'account,appearance',
      'Account must precede Appearance in Settings',
    );
    for (const button of firstTwo) {
      button.focus();
      check(
        document.activeElement === button,
        `Settings keyboard order missed ${button.dataset.settingsOpen}`,
      );
    }
  };
  const checkCategoryNavigation = (category, symbol, back, panes, check, labelText = '') => {
    const pane = panes.find((candidate) => candidate.dataset.settingsPane === category);
    const heading = pane.querySelector(':scope > h2, :scope > .card > h2, :scope > form > h2');
    const icon = heading.querySelector('svg.icon');
    const use = icon?.querySelector('use');
    const backIcon = back.querySelector('svg.icon use');
    check(
      use?.getAttribute('href') === `#i-${symbol}` &&
        icon.getAttribute('aria-hidden') === 'true' &&
        backIcon?.getAttribute('href') === '#i-back' &&
        back.classList.contains('quiet'),
      `Settings ${category} lost its Back or destination icon`,
    );
    const backBounds = back.getBoundingClientRect();
    const headingBounds = heading.getBoundingClientRect();
    check(
      backBounds.top <= headingBounds.top && backBounds.left <= headingBounds.left,
      `Settings ${category} Back is not leading the destination heading`,
    );
    if (labelText) {
      check(
        heading.textContent.trim() === labelText,
        `Settings ${category} changed its accessible heading name`,
      );
    }
  };
  const checkCategoryNegativeControls = (back, panes) => {
    const use = back.querySelector('svg.icon use');
    const previous = use.getAttribute('href');
    use.setAttribute('href', '#i-profile');
    let rejected = false;
    try {
      checkCategoryNavigation('account', 'profile', back, panes, (ok) => {
        if (!ok) {
          throw new Error('invalid icon');
        }
      });
    } catch {
      rejected = true;
    }
    use.setAttribute('href', previous);
    if (!rejected) {
      throw new Error('mismatched destination icon passed');
    }
    back.style.position = 'absolute';
    back.style.right = '0';
    back.style.left = 'auto';
    rejected = false;
    try {
      checkCategoryNavigation('account', 'profile', back, panes, (ok) => {
        if (!ok) {
          throw new Error('right Back');
        }
      });
    } catch {
      rejected = true;
    }
    back.style.position = '';
    back.style.right = '';
    back.style.left = '';
    if (!rejected) {
      throw new Error('right-aligned Back passed');
    }
  };
  const checkCategoryRows = (root, back, panes, check) => {
    const icons = {
      appearance: 'palette',
      privacy: 'shield',
      notifications: 'bell',
      photos: 'photo',
      node: 'network',
      account: 'profile',
      about: 'info',
    };
    checkSettingsCategoryOrder(root, check);
    for (const [category, symbol] of Object.entries(icons)) {
      const button = root.querySelector(`[data-settings-open="${category}"]`);
      const icon = button?.querySelector('svg[aria-hidden="true"]');
      const label = button?.querySelector('span[data-i18n]');
      const drawing = icon?.querySelector('use');
      check(
        drawing?.getAttribute('href') === `#i-${symbol}` &&
          document.getElementById(`i-${symbol}`) instanceof SVGSymbolElement &&
          label?.textContent.trim() &&
          label.textContent === appApi.strings[label.dataset.i18n] &&
          !button.hasAttribute('aria-label') &&
          !button.hasAttribute('aria-labelledby'),
        `Settings ${category} must have its mapped icon and localized accessible name`,
      );
      const glyph = icon.getBoundingClientRect();
      const text = label.getBoundingClientRect();
      check(
        drawing.getBBox().width > 0 && glyph.height > 0 && glyph.right < text.left,
        `Settings ${category} icon must be visible to the left of its label`,
      );
      button.click();
      checkCategoryNavigation(category, symbol, back, panes, check, label.textContent);
      check(root.hidden && !back.hidden, 'Category navigation failed');
      check(
        panes
          .filter((pane) => !pane.hidden)
          .map((pane) => pane.dataset.settingsPane)
          .join() === category,
        `Settings ${category} opened the wrong category`,
      );
      back.click();
      check(!root.hidden && document.activeElement === button, 'Settings Back lost focus');
    }
    checkCategoryNegativeControls(back, panes);
  };
  const checkNavigationOrder = (check) => {
    const expected = ['nav-search', 'nav-chats', 'nav-profile', 'nav-settings'].join();
    const previousWidth = document.body.style.width;
    try {
      for (const width of ['720px', '360px']) {
        document.body.style.width = width;
        const buttons = [...document.querySelectorAll('#sidebar > button.nav')];
        check(
          buttons.map((button) => button.id).join() === expected,
          `Navigation order at ${width}`,
        );
        for (const button of buttons) {
          button.focus();
          check(document.activeElement === button, `Keyboard navigation missed ${button.id}`);
        }
      }
    } finally {
      document.body.style.width = previousWidth;
    }
  };
  const checkConnectionDotGeometry = (connection, check) => {
    const avatar = connection
      .closest('#sidebar-identity')
      .querySelector('.avatar')
      .getBoundingClientRect();
    const element = connection.querySelector('.connection-dot');
    const dot = element.getBoundingClientRect();
    const style = getComputedStyle(element);
    const above = avatar.top - (dot.top + dot.height / 2);
    const left = avatar.left - (dot.left + dot.width / 2);
    check(
      above >= 1 &&
        above <= 4 &&
        left >= 1 &&
        left <= 4 &&
        style.zIndex >= 1 &&
        style.boxShadow !== 'none',
      'Sidebar status dot is not stacked and halo-separated above the avatar',
    );
  };
  const checkLegacyStatusDotIsRejected = (connection, check) => {
    const dot = connection.querySelector('.connection-dot');
    const previous = dot.style.cssText;
    dot.style.cssText = 'top:0;inset-inline-start:0;z-index:auto;box-shadow:none';
    let rejected = false;
    try {
      checkConnectionDotGeometry(connection, check);
    } catch {
      rejected = true;
    } finally {
      dot.style.cssText = previous;
    }
    if (!rejected) {
      throw new Error('legacy unstacked status dot was accepted');
    }
  };
  const checkConnectionShortcut = (check) => {
    const connection = document.getElementById('connection-status');
    check(
      connection.closest('#sidebar-identity')?.querySelector('.avatar[data-own]') &&
        document.querySelectorAll('#connection-status').length === 1,
      'Sidebar profile and network must share the header',
    );
    check(connection.getBoundingClientRect().width > 0, 'Connection status is hidden');
    const networkName =
      document.getElementById('network-name').value || appApi.strings['network.name.public'];
    const state = connection.dataset.state;
    const stateLabel = appApi.strings[`connection.${state}`];
    const letters = connection.querySelector('[data-avatar-letters]').textContent;
    const accessibleLabel = [letters, stateLabel].filter(Boolean).join(': ');
    check(
      connection.title === stateLabel &&
        connection.getAttribute('aria-label') === accessibleLabel &&
        connection.querySelector('.connection-label').textContent === stateLabel &&
        !connection.textContent.includes(networkName) &&
        !connection.title.includes(networkName),
      'Sidebar connection exposes a network name instead of only the localized state',
    );
    checkConnectionDotGeometry(connection, check);
    const profile = document.getElementById('sidebar-profile-name').getBoundingClientRect();
    const avatar = connection
      .closest('#sidebar-identity')
      .querySelector('.avatar')
      .getBoundingClientRect();
    check(
      Math.abs(profile.top + profile.height / 2 - (avatar.top + avatar.height / 2)) <= 1,
      'Sidebar profile name is not vertically centered with the avatar',
    );
    checkLegacyStatusDotIsRejected(connection, check);
    connection.focus();
    check(document.activeElement === connection, 'Connection status is not keyboard focusable');
    checkNavigationOrder(check);
    connection.click();
    check(
      !document.getElementById('profile-area').hidden &&
        document.getElementById('network').parentElement.id === 'network-area' &&
        document.getElementById('network-area').parentElement.id === 'profile-area' &&
        !document.getElementById('network-area').nextElementSibling &&
        document.activeElement.id === 'network-name',
      'Connection status did not open the existing network editor last in Profile',
    );
    document.getElementById('nav-settings').click();
  };
  smoke.checkSettingsNavigation = async () => {
    await openArea('settings');
    const root = document.getElementById('settings-root');
    const back = document.getElementById('settings-back');
    const panes = [...document.querySelectorAll('[data-settings-pane]')];
    const check = (ok, reason) => {
      if (!ok) {
        throw new Error(reason);
      }
    };
    check(
      !root.hidden &&
        back.hidden &&
        root.children.length === 7 &&
        !document.querySelector('#sidebar [data-area="network-area"]'),
      'Settings root is not bounded',
    );
    checkCategoryRows(root, back, panes, check);
    checkConnectionShortcut(check);
    for (const [parent, child] of [
      ['account', 'identities'],
      ['account', 'devices'],
      ['privacy', 'blocked'],
      ['privacy', 'passed'],
      ['privacy', 'views'],
    ]) {
      root.querySelector(`[data-settings-open="${parent}"]`).click();
      document
        .querySelector(`[data-settings-pane="${parent}"] [data-settings-open="${child}"]`)
        .click();
      check(
        !document.querySelector(`[data-settings-pane="${child}"]`).hidden,
        'Collection is not separate',
      );
      back.click();
      check(
        !document.querySelector(`[data-settings-pane="${parent}"]`).hidden,
        'Collection Back lost parent',
      );
      back.click();
    }
    appApi.openSettingsPane('privacy');
    document.dispatchEvent(new Event('dyapp:identity-change'));
    check(
      !root.hidden && panes.every((pane) => pane.hidden),
      'Identity change retained a category',
    );
    checkPreferenceSwitches(check);
    await smoke.checkAboutReportProblem(check);
  };
})();
