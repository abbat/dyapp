import { byId as domById } from './dom.js';
import { sizeText } from './formatting.js';
import { identityCurrent, identityState } from './identity-state.js';
import { invoke } from './ipc.js';
import { pluralText, strings } from './locale.js';
import { progress } from './ui-progress.js';
export const controller = {};
/** @type {Promise<void> | undefined} */
controller.stickerRemoved = undefined;
/** @type {Promise<void> | undefined} */
controller.stickerImported = undefined;

// Each disclosure opening owns its reads, picker and import completion.
const panel = domById('sticker-packs', HTMLDetailsElement);
const manager = domById('sticker-manager', HTMLDialogElement);
/** @typedef {{ generation: number, identityId: string, call: import('./ipc.js').Invoke,
 *   busy: boolean, next: number[] | null, maxArchiveBytes: number | null }} ManagerView */
/** @type {Element | null} */
let openedFrom = null;
/** @param {string} key */
const text = (key) => strings[`stickers.${key}`];
/** @type {ManagerView | null} */
let view = null;
/** @type {{ target: ManagerView, id: number[], button: HTMLButtonElement } | null} */
let removing = null;
const dialog = domById('sticker-remove-dialog', HTMLDialogElement);
/** @param {number[]} id */
const hexId = (id) => id.map((byte) => byte.toString(16).padStart(2, '0')).join('');
/** @param {ManagerView | null} target @returns {target is ManagerView} */
const active = (target) =>
  Boolean(
    target && view === target && panel.open && identityCurrent(target.generation) && manager.open,
  );
/** @param {string} key */
const message = (key, error = false) => {
  domById('sticker-status', HTMLParagraphElement).textContent = key ? text(key) : '';
  domById('sticker-status', HTMLParagraphElement).hidden = !key;
  domById('sticker-status', HTMLParagraphElement).classList.toggle('error', error);
};
/** @param {boolean} value @param {ManagerView} target */
const busy = (target, value) => {
  target.busy = value;
  domById('sticker-import', HTMLButtonElement).disabled = value || target.maxArchiveBytes === null;
  for (const id of ['sticker-refresh', 'sticker-next']) {
    domById(id, HTMLButtonElement).disabled = value;
  }
  for (const button of domById('sticker-list', HTMLUListElement).querySelectorAll('button')) {
    button.disabled = value;
  }
};
/** @param {string} key @param {unknown} error */
const failure = (key, error) => {
  message(key, true);
  const reason = String(error);
  const showDetails = reason !== '<untrusted>' && reason !== 'Error: <untrusted>';
  const details = domById('sticker-details', HTMLDetailsElement);
  details.hidden = !showDetails;
  if (!showDetails) {
    details.open = false;
  }
  domById('sticker-reason', HTMLParagraphElement).textContent = showDetails ? reason : '';
};
/** @param {import('./ipc.js').StickerPack} entry @param {ManagerView} target */
const row = (entry, target) => {
  const item = document.createElement('li');
  const name = document.createElement('strong');
  const count = entry.error ? null : entry.stickers;
  name.textContent = count === null ? text('unreadable') : entry.name;
  const info = document.createElement('p');
  info.className = 'caption';
  info.textContent =
    count === null
      ? text('unreadableHint')
      : pluralText('stickers.item', count)
          .replace('{count}', String(count))
          .replace('{size}', sizeText(entry.bytes));
  const idLabel = document.createElement('p');
  idLabel.className = 'caption';
  idLabel.textContent = text('packId');
  const id = document.createElement('code');
  id.textContent = hexId(entry.id).slice(0, 8);
  id.setAttribute('aria-label', text('packId'));
  const remove = document.createElement('button');
  remove.type = 'button';
  remove.className = 'btn quiet';
  remove.textContent = text('remove');
  remove.setAttribute(
    'aria-label',
    `${text('remove')} ${name.textContent} ${hexId(entry.id).slice(0, 8)}`,
  );
  remove.addEventListener('click', () => {
    if (!active(target) || target.busy || !remove.isConnected) {
      return;
    }
    closeDialog();
    removing = { target, id: [...entry.id], button: remove };
    domById('sticker-remove-name', HTMLParagraphElement).textContent = name.textContent;
    const fullId = hexId(entry.id);
    domById('sticker-remove-id', HTMLElement).textContent = fullId;
    dialog.hidden = false;
    dialog.showModal();
    domById('sticker-remove-cancel', HTMLButtonElement).focus();
  });
  item.append(name, idLabel, id, info, remove);
  return item;
};
/** @param {string} notice @param {import('./ipc.js').StickerPacks} page */
const showCollectionStatus = (page, notice) => {
  const usage = text('usage').replace('{used}', sizeText(page.usedBytes));
  domById('sticker-hint', HTMLParagraphElement).hidden = notice === 'saved';
  message('');
  domById('sticker-status', HTMLParagraphElement).textContent =
    `${notice ? `${text(notice)} ` : ''}${page.entries.length > 0 ? usage : `${text('empty')} ${usage}`}`;
  domById('sticker-status', HTMLParagraphElement).hidden = false;
};
/** @param {unknown} value */
const nativeArchiveLimit = (value) => {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value <= 0) {
    throw new Error('invalid sticker archive limit');
  }
  return value;
};
/** @param {number[] | null} [after] @param {ManagerView} target */
const load = async (target, after = null, notice = '') => {
  const paging = document.activeElement === domById('sticker-next', HTMLButtonElement);
  busy(target, true);
  message('loading');
  domById('sticker-details', HTMLDetailsElement).hidden = true;
  let lastPage = false;
  try {
    const page = await target.call('saved_sticker_packs', {
      identityId: target.identityId,
      after,
    });
    if (!active(target)) {
      return;
    }
    target.maxArchiveBytes = nativeArchiveLimit(page.maxArchiveBytes);
    target.next = page.next;
    lastPage = !page.next;
    domById('sticker-list', HTMLUListElement).replaceChildren(
      ...page.entries.map((entry) => row(entry, target)),
    );
    domById('sticker-next', HTMLButtonElement).hidden = !page.next;
    domById('sticker-unknown', HTMLParagraphElement).hidden = !page.unrecognizedFiles;
    showCollectionStatus(page, notice);
  } catch (error) {
    if (active(target)) {
      failure('error', error);
    }
  } finally {
    if (active(target)) {
      busy(target, false);
      if (paging && lastPage) {
        domById('sticker-refresh', HTMLButtonElement).focus();
      }
    }
  }
};
const closeDialog = () => {
  removing = null;
  if (dialog.open) {
    dialog.close();
  }
  dialog.hidden = true;
  domById('sticker-remove-name', HTMLParagraphElement).textContent = '';
  domById('sticker-remove-id', HTMLElement).replaceChildren();
};
dialog.addEventListener('close', () => {
  if (!dialog.open) {
    closeDialog();
  }
});
const cancelRemoval = () => {
  const selection = removing;
  closeDialog();
  if (selection && active(selection.target) && selection.button.isConnected) {
    selection.button.focus();
  }
};
domById('sticker-remove-cancel', HTMLButtonElement).addEventListener('click', cancelRemoval);
dialog.addEventListener('cancel', (event) => {
  event.preventDefault();
  cancelRemoval();
});
/** @param {number[]} packId @param {ManagerView} target */
const removeSelected = async (target, packId) => {
  try {
    await target.call('remove_saved_sticker_pack', {
      identityId: target.identityId,
      packId,
    });
    if (active(target)) {
      await load(target, null, 'removed');
    }
  } catch (error) {
    if (active(target)) {
      await load(target);
      if (active(target)) {
        failure('removeError', error);
      }
    }
  } finally {
    if (active(target)) {
      busy(target, false);
      domById('sticker-refresh', HTMLButtonElement).focus();
    }
  }
};
domById('sticker-remove-confirm', HTMLButtonElement).addEventListener('click', () => {
  const selection = removing;
  if (!dialog.open || !selection || !active(selection.target) || selection.target.busy) {
    return;
  }
  closeDialog();
  const target = selection.target;
  busy(target, true);
  message('removing');
  controller.stickerRemoved = removeSelected(target, selection.id);
});
const close = () => {
  view = null;
  closeDialog();
  if (manager.open) {
    manager.close();
  }
  manager.hidden = true;
  openedFrom = null;
  panel.open = false;
  domById('sticker-file', HTMLInputElement).value = '';
  domById('sticker-list', HTMLUListElement).replaceChildren();
  domById('sticker-next', HTMLButtonElement).hidden = true;
  domById('sticker-unknown', HTMLParagraphElement).hidden = true;
  domById('sticker-hint', HTMLParagraphElement).hidden = false;
  domById('sticker-details', HTMLDetailsElement).hidden = true;
  domById('sticker-details', HTMLDetailsElement).open = false;
  domById('sticker-reason', HTMLParagraphElement).textContent = '';
  message('');
};
const open = (call = invoke) => {
  const identity = identityState.current;
  if (identity?.status !== 'ready') {
    close();
    return Promise.resolve();
  }
  closeDialog();
  if (!manager.open) {
    openedFrom = document.activeElement;
    manager.hidden = false;
    manager.showModal();
  }
  panel.open = true;
  /** @type {ManagerView} */
  const target = {
    generation: identityState.generation,
    identityId: identity.peerId,
    call,
    busy: false,
    next: null,
    maxArchiveBytes: null,
  };
  view = target;
  domById('sticker-list', HTMLUListElement).replaceChildren();
  domById('sticker-next', HTMLButtonElement).hidden = true;
  domById('sticker-unknown', HTMLParagraphElement).hidden = true;
  return load(target);
};
/** @param {File} file @param {ManagerView | null} target */
const prepareImport = (file, target) => {
  if (!file || !active(target) || target.busy || target.maxArchiveBytes === null) {
    return false;
  }
  domById('sticker-details', HTMLDetailsElement).hidden = true;
  if (file.size > target.maxArchiveBytes) {
    message('tooLarge', true);
    return false;
  }
  busy(target, true);
  message('importing');
  domById('sticker-details', HTMLDetailsElement).hidden = true;
  return true;
};
/** @param {unknown} error @param {ManagerView | null} target */
const showImportFailure = (target, error) => {
  if (active(target)) {
    failure(
      String(error) === 'saved sticker pack quota exceeded' ? 'quota' : 'importFailed',
      error,
    );
  }
};
/** @param {File} file */
const importFile = async (file, target = view) => {
  const maxBytes = target?.maxArchiveBytes;
  if (maxBytes == null || !prepareImport(file, target)) {
    return;
  }
  try {
    const bytes = await file.arrayBuffer();
    if (!active(target)) {
      return;
    }
    if (bytes.byteLength > maxBytes) {
      message('tooLarge', true);
      return;
    }
    await target.call('import_sticker_pack', {
      identityId: target.identityId,
      bytes: Array.from(new Uint8Array(bytes)),
    });
    if (active(target)) {
      await load(target, null, 'saved');
    }
  } catch (error) {
    showImportFailure(target, error);
  } finally {
    if (active(target)) {
      busy(target, false);
    }
  }
};
panel.addEventListener('toggle', () => {
  if (panel.open) {
    if (!view) {
      progress.stickersShown = open();
    }
  } else {
    close();
  }
});
domById('sticker-refresh', HTMLButtonElement).addEventListener('click', () => {
  if (active(view) && !view.busy) {
    progress.stickersShown = load(view);
  }
});
domById('sticker-next', HTMLButtonElement).addEventListener('click', () => {
  if (active(view) && !view.busy && view.next) {
    progress.stickersShown = load(view, view.next);
  }
});
domById('sticker-import', HTMLButtonElement).addEventListener('click', () => {
  if (!active(view) || view.busy || view.maxArchiveBytes === null) {
    return;
  }
  const target = view;
  // The chooser owns this element; its late change must never inherit another opening's owner.
  const input = /** @type {HTMLInputElement} */ (
    domById('sticker-file', HTMLInputElement).cloneNode()
  );
  input.value = '';
  domById('sticker-file', HTMLInputElement).replaceWith(input);
  input.addEventListener('change', () => {
    const file = input.files?.[0];
    input.value = '';
    if (file) {
      controller.stickerImported = importFile(file, target);
    }
  });
  input.click();
});
const dismiss = () => {
  const button = openedFrom;
  close();
  if (button instanceof HTMLElement && button.isConnected && !button.matches(':disabled')) {
    button.focus();
  }
  document.dispatchEvent(new Event('dyapp:sticker-manager-close'));
};
domById('sticker-manager-cancel', HTMLButtonElement).addEventListener('click', dismiss);
manager.addEventListener('cancel', (event) => {
  event.preventDefault();
  dismiss();
});
// A queued close event from an earlier opening must not close a newly reopened manager.
manager.addEventListener('close', () => {
  if (!manager.open) {
    close();
  }
});
document.addEventListener('dyapp:identity-change', close);
document.addEventListener('dyapp:area-change', close);
/** @param {Pick<import('./chat-state.js').ChatSticker, 'emoji' | 'packName'>} sticker */
controller.stickerMessageText = (sticker) =>
  text('message')
    .replace('{emoji}', () => sticker.emoji)
    .replace('{name}', () => sticker.packName);
controller.stickerCollection = { open, close, importFile };
