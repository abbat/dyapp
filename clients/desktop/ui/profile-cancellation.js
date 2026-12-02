import { byId as domById } from './dom.js';

const cancelPending = domById('profile-cancel-pending', HTMLButtonElement);
/** @param {import('./profile-fields.js').ProfileView} view @param {typeof import('./ipc.js').invoke} call
 * @param {() => boolean} currentIdentity
 * @param {(key: 'profile.cancelPendingPublicationFailed') => void} reportFailure
 */
export const showPendingCancellation = (view, call, currentIdentity, reportFailure) => {
  const id = view.cancellablePublication;
  cancelPending.hidden = !id;
  cancelPending.disabled = false;
  cancelPending.onclick = id ? () => cancel(id, call, currentIdentity, reportFailure) : null;
};

/**
 * @param {number[]} id
 * @param {typeof import('./ipc.js').invoke} call
 * @param {() => boolean} currentIdentity
 * @param {(key: 'profile.cancelPendingPublicationFailed') => void} reportFailure
 */
const cancel = async (id, call, currentIdentity, reportFailure) => {
  if (!currentIdentity()) return;
  cancelPending.disabled = true;
  const cancelled = await call('cancel_pending_publication', { id }).catch(() => false);
  if (!currentIdentity()) return;
  if (cancelled) {
    cancelPending.hidden = true;
  } else {
    reportFailure('profile.cancelPendingPublicationFailed');
    const current = await call('load_profile').catch(() => null);
    if (!currentIdentity()) return;
    if (current) showPendingCancellation(current, call, currentIdentity, reportFailure);
  }
  cancelPending.disabled = false;
};
