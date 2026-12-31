import { byId } from './dom.js';
import { invoke } from './ipc.js';
import { strings, stringsShown } from './locale.js';

/**
 * @typedef {'6h' | '12h' | 'day' | 'week'} UpdateInterval
 * @typedef {'neverChecked' | 'notPublished' | 'current' | 'destinationUnavailable' |
 *   'available' | 'required'} UpdateAvailability
 * @typedef {'manual' | 'launchOrResume' | 'timer' | 'networkRestored'} UpdateTrigger
 * @typedef {{ version: string, method: 'package' | 'store' | 'build-from-source' }} UpdateOffer
 * @typedef {{ interval: UpdateInterval, availability: UpdateAvailability,
 *   offer: UpdateOffer | null, notice: boolean, failed: boolean }} UpdateState
 * @typedef {{ kind: 'busy' | 'notDue' | 'validated' | 'failed' | 'dismissed' | 'ignored',
 *   state: UpdateState }} UpdateCheck
 */

const card = document.createElement('div');
card.className = 'card';
card.id = 'update-card';
const title = document.createElement('h2');
title.dataset.i18n = 'settings.updates';
const intervalLabel = document.createElement('label');
intervalLabel.htmlFor = 'update-interval';
intervalLabel.dataset.i18n = 'updates.interval';
const interval = document.createElement('select');
interval.id = 'update-interval';
for (const value of ['6h', '12h', 'day', 'week']) {
  const option = document.createElement('option');
  option.value = value;
  option.dataset.i18n = `updates.${value}`;
  interval.append(option);
}
const check = document.createElement('button');
check.type = 'button';
check.id = 'update-check';
check.className = 'btn';
check.dataset.i18n = 'updates.check';
const status = document.createElement('p');
status.id = 'update-status';
status.className = 'caption';
status.setAttribute('role', 'status');
const notice = document.createElement('div');
notice.id = 'update-notice';
notice.className = 'notice';
notice.hidden = true;
const version = document.createElement('p');
version.id = 'update-version';
const actions = document.createElement('div');
actions.className = 'actions';
const open = document.createElement('button');
open.type = 'button';
open.id = 'update-open';
open.className = 'btn primary';
open.dataset.i18n = 'updates.open';
const dismiss = document.createElement('button');
dismiss.type = 'button';
dismiss.id = 'update-dismiss';
dismiss.className = 'btn quiet';
dismiss.dataset.i18n = 'updates.later';
actions.append(open, dismiss);
notice.append(version, actions);
card.append(title, intervalLabel, interval, check, status, notice);

/** @type {UpdateState | null} */
let current = null;
let pending = false;

const availabilityText = () => ({
  neverChecked: strings['updates.neverChecked'],
  notPublished: strings['updates.notPublished'],
  current: strings['updates.current'],
  destinationUnavailable: strings['updates.destinationUnavailable'],
  available: strings['updates.available'],
  required: strings['updates.required'],
});

/** @param {UpdateState} state */
const render = (state) => {
  current = state;
  interval.value = state.interval;
  status.textContent = state.failed
    ? strings['updates.failed']
    : availabilityText()[state.availability];
  notice.hidden = !state.notice;
  if (state.offer) {
    version.textContent = availabilityText()[state.availability].replace(
      '{version}',
      state.offer.version,
    );
  } else {
    version.textContent = '';
  }
};

/** @param {() => Promise<UpdateState | UpdateCheck>} call */
const act = async (call) => {
  try {
    const result = await call();
    if ('state' in result) {
      render(result.state);
    } else {
      render(result);
    }
    return result;
  } catch {
    status.textContent = strings['updates.failed'];
    return null;
  }
};

/** @param {UpdateTrigger} trigger */
const checkNow = async (trigger) => {
  if (pending) {
    return;
  }
  pending = true;
  check.disabled = true;
  status.textContent = strings['updates.checking'];
  try {
    await act(() => invoke('update_check', { trigger }));
  } finally {
    pending = false;
    check.disabled = false;
  }
};

interval.addEventListener('change', () => {
  const selected = /** @type {UpdateInterval} */ (interval.value);
  void act(() => invoke('update_set_interval', { interval: selected }));
});
check.addEventListener('click', () => {
  void checkNow('manual');
});
open.addEventListener('click', () => {
  void invoke('update_open_release');
});
dismiss.addEventListener('click', () => {
  const offer = current?.offer;
  if (offer) {
    void act(() => invoke('update_dismiss', { version: offer.version }));
  }
});

export const updatesUiShown = stringsShown.then(() => {
  byId('settings-report-problem', HTMLButtonElement).before(card);
  const translated = [title, intervalLabel, check, open, dismiss, ...interval.options];
  for (const element of translated) {
    const key = element.dataset.i18n;
    if (key) {
      element.textContent = strings[key];
    }
  }
  return checkNow('launchOrResume');
});
