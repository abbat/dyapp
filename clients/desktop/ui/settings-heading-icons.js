export const installSettingsHeadingIcons = () => {
  /** @param {string} symbol */
  const icon = (symbol) => {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('class', 'icon');
    svg.setAttribute('aria-hidden', 'true');
    const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
    use.setAttribute('href', `#i-${symbol}`);
    svg.append(use);
    return svg;
  };
  for (const id of ['settings-back', 'settings-category-back']) {
    const back = document.getElementById(id);
    if (!back) {
      continue;
    }
    back.prepend(icon('back'));
    back.classList.add('quiet');
  }
  /** @type {Record<string, string>} */
  const icons = {
    account: 'profile',
    appearance: 'palette',
    privacy: 'shield',
    notifications: 'bell',
    photos: 'photo',
    node: 'network',
    about: 'info',
  };
  for (const pane of document.querySelectorAll('[data-settings-pane]')) {
    if (!(pane instanceof HTMLElement)) {
      throw new Error('Settings pane is not an HTMLElement');
    }
    const name = pane.dataset.settingsPane;
    const heading = pane.querySelector(':scope > h2, :scope > .card > h2, :scope > form > h2');
    const symbol = name && icons[name];
    if (!symbol) {
      continue;
    }
    if (!heading) {
      throw new Error(`Settings ${name} heading is missing`);
    }
    heading.prepend(icon(symbol));
  }
};
