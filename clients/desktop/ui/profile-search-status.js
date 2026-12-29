import { byId as domById } from './dom.js';
import { identityState, identityCurrent } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings as localeModule_strings } from './locale.js';
import * as profileFieldsModule from './profile-fields.js';

/**
 * @param {HTMLParagraphElement} status @param {string} open @param {string} detail
 * @param {string} key
 */
export const statusMessage = (status, open, key, detail) => {
  status.textContent = `${localeModule_strings[key]}${detail ? ` ${detail}` : ''}`;
  const offline = key.endsWith('.notConnected');
  status.classList.toggle('error', offline);
  domById(open, HTMLElement).hidden = !offline;
};

/** @param {(view: profileFieldsModule.ProfileView) => void} showHidden
 * @param {HTMLParagraphElement} profileStatus @param {() => number} getStatusRevision */
export const profileSearchStatus = (showHidden, profileStatus, getStatusRevision) => {
  const searchWait = domById('profile-search-wait', HTMLParagraphElement);
  /** @type {number | undefined} */
  let searchWaitTimer;
  const sendSearchProfile = (generation = identityState.generation, call = invoke) => {
    if (!identityCurrent(generation)) {
      return Promise.resolve();
    }
    const statusRevision = getStatusRevision();
    return call('send_search_profile').then(
      (view) => {
        if (!identityCurrent(generation)) {
          return;
        }
        showSearchWait(view);
        const pending = profileStatus.dataset.statusKey === 'profile.publishedPending';
        if (statusRevision === getStatusRevision() && (!pending || view.published)) {
          showHidden(view);
        }
      },
      () => {
        // The completion callback is optional for this operation.
      },
    );
  };
  /** @param {profileFieldsModule.ProfileView} view */
  const showSearchWait = (view, send = sendSearchProfile) => {
    clearTimeout(searchWaitTimer);
    const generation = identityState.generation;
    const minutes = view.searchMinutes;
    searchWait.hidden = minutes == null;
    if (minutes == null) {
      return;
    }
    searchWait.textContent = minutes
      ? localeModule_strings['profile.searchIn'].replace('{minutes}', String(minutes))
      : localeModule_strings['profile.searchPending'];
    searchWaitTimer = setTimeout(
      () => {
        if (identityCurrent(generation)) {
          send(generation);
        }
      },
      (minutes || 1) * 60_000,
    );
  };
  /** @param {profileFieldsModule.ProfileView} view */
  const profileRecoveryMetadata = (view) => {
    showSearchWait(view);
    const pending = profileStatus.dataset.statusKey === 'profile.publishedPending';
    if (!pending || view.published || view.hidden) {
      showHidden(view);
    }
  };
  const clearSearchWait = () => {
    clearTimeout(searchWaitTimer);
    searchWaitTimer = undefined;
  };
  return { sendSearchProfile, showSearchWait, profileRecoveryMetadata, clearSearchWait };
};
