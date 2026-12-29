import { byId as domById, eventDetail } from './dom.js';
import { identityCurrent, identityState } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings } from './locale.js';
import { loadPeerNames, controller as peerNamesController } from './peer-names.js';
import { receivedViewState as collectionState } from './received-view-state.js';
import { withPlaces, searchMain, openFound } from './search.js';
export const controller = {};
/** @type {Promise<void> | undefined} */
controller.savedOpened = undefined;
/** @type {Promise<void> | undefined} */
controller.savedRemoved = undefined;
/** @type {Promise<void> | undefined} */
controller.savedShown = undefined;

// The list reads local IDs and labels; only pressing a row fetches a verified profile.
const savedPanel = domById('saved-profiles', HTMLDetailsElement);
const savedRows = domById('saved-profile-rows', HTMLUListElement);
const savedStatus = domById('saved-profile-status', HTMLParagraphElement);
const savedRefresh = domById('saved-profile-refresh', HTMLButtonElement);
const query = domById('saved-profile-query', HTMLInputElement);
const previous = domById('saved-profile-previous', HTMLButtonElement);
const next = domById('saved-profile-next', HTMLButtonElement);
const pageLabel = domById('saved-profile-page', HTMLParagraphElement);
/** @type {ReturnType<typeof collectionState> | undefined} */
let model;
/** @type {import('./ipc.js').ReceivedViewPage | null} */
let rendered = null;
/**
 * @typedef {{ run: number, generation: number, call: import('./ipc.js').Invoke }} SavedContext
 * @typedef {{ peerId: string, context: SavedContext, row: HTMLLIElement }} SavedRow
 * @typedef {SavedRow & { open: HTMLButtonElement, selection: number }} SavedOpening
 * @typedef {SavedRow & { open: HTMLButtonElement, remove: HTMLButtonElement }} SavedActions
 */
let savedRun = 0;
let savedSelection = 0;
let savedCall = invoke;
/** @param {SavedContext} context */
const savedCurrent = (context) =>
  context.run === savedRun && identityCurrent(context.generation) && savedPanel.open;
/** @param {string} key */
const savedMessage = (key) => {
  savedStatus.textContent = key ? strings[`favorites.${key}`] : '';
};
/** @param {SavedOpening} opening */
const openSavedProfile = async ({ peerId, context, row, open, selection }) => {
  const [found] = await withPlaces([await context.call('shared_profile', { peerId })]);
  if (
    selection === savedSelection &&
    savedCurrent(context) &&
    row.isConnected &&
    !searchMain.hidden &&
    !domById('search-area', HTMLElement).hidden
  ) {
    openFound(found, open, context.call);
  }
};
/** @param {SavedRow} selection */
const removeSavedProfile = async ({ peerId, context, row }) => {
  await context.call('set_favorite', { peerId, favorite: false });
  if (!savedCurrent(context) || !row.isConnected) {
    return;
  }
  await controller.showSaved(context.call);
  if (savedPanel.open && identityCurrent(context.generation)) {
    savedRefresh.focus();
  }
};
/** @param {boolean} opening @param {number} selection @param {SavedContext} context @param {HTMLLIElement} row */
const savedRowFailure = (opening, selection, context, row) => {
  if ((!opening || selection === savedSelection) && savedCurrent(context) && row.isConnected) {
    savedMessage(opening ? 'openFailed' : 'changeFailed');
  }
};
/** @param {SavedActions} actions */
const savedRowAction = ({ peerId, context, row, open, remove }) => {
  let busy = false;
  /** @param {boolean} opening */
  const run = async (opening) => {
    if (busy || model?.state.busy || !savedCurrent(context) || !row.isConnected) {
      return;
    }
    const selection = opening ? ++savedSelection : savedSelection;
    busy = true;
    open.disabled = true;
    remove.disabled = true;
    savedMessage(opening ? 'opening' : 'saving');
    try {
      if (opening) {
        await openSavedProfile({ peerId, context, row, open, selection });
      } else {
        await removeSavedProfile({ peerId, context, row });
      }
    } catch {
      savedRowFailure(opening, selection, context, row);
    } finally {
      if (savedCurrent(context) && row.isConnected) {
        busy = false;
        open.disabled = false;
        remove.disabled = false;
      }
    }
  };
  return run;
};
/**
 * @param {string} peerId
 * @param {SavedContext} context
 */
const savedRow = (peerId, context) => {
  const row = document.createElement('li');
  row.className = 'actions';
  row.dataset.peerId = peerId;
  const open = document.createElement('button');
  open.type = 'button';
  open.className = 'btn';
  open.append(peerNamesController.peerLabelContent(peerId));
  const remove = document.createElement('button');
  remove.type = 'button';
  remove.className = 'btn quiet';
  remove.textContent = strings['favorites.remove'];
  remove.setAttribute(
    'aria-label',
    `${strings['favorites.remove']} ${peerNamesController.peerName(peerId)}`,
  );
  const run = savedRowAction({ peerId, context, row, open, remove });
  open.addEventListener('click', () => {
    controller.savedOpened = run(true);
  });
  remove.addEventListener('click', () => {
    controller.savedRemoved = run(false);
  });
  row.append(open, remove);
  return row;
};
/**
 * @param {import('./ipc.js').ReceivedViewPage | null} page
 * @param {number} generation
 * @param {import('./ipc.js').Invoke} call
 */
const replacePageRows = (page, generation, call) => {
  rendered = page;
  const context = { run: ++savedRun, generation, call };
  const restoreFocus = savedRows.contains(document.activeElement);
  savedRows.replaceChildren(
    ...(page?.entries.map(({ target }) => savedRow(target, context)) ?? []),
  );
  if (restoreFocus) {
    query.focus();
  }
};

/** @param {number} generation @param {import('./ipc.js').Invoke} call */
const renderPage = (generation, call) => {
  if (!model) {
    return;
  }
  const { page, busy, failed } = model.state;
  if (page !== rendered) {
    replacePageRows(page, generation, call);
  }
  for (const button of savedRows.querySelectorAll('button')) {
    if (busy) {
      button.setAttribute('aria-disabled', 'true');
    } else {
      button.removeAttribute('aria-disabled');
    }
  }
  previous.disabled = busy || page?.previous == null;
  next.disabled = busy || page?.next == null;
  savedRefresh.disabled = busy;
  if (failed) {
    savedMessage('listFailed');
  } else if (busy) {
    savedMessage('listLoading');
  } else {
    savedMessage(page?.matched ? '' : 'empty');
  }
  pageLabel.textContent = page
    ? strings['settings.collection.page']
        .replace('{page}', String(page.number))
        .replace('{pages}', String(page.pages))
        .replace('{count}', String(page.matched))
    : '';
};

controller.showSaved = async (call = savedCall) => {
  if (call !== savedCall || !model) {
    model?.cancel();
    savedCall = call;
    const generation = identityState.generation;
    model = collectionState(
      async (searchText, cursor) => {
        const page = await call('saved_profile_page', { query: searchText, cursor });
        if (identityCurrent(generation) && savedPanel.open) {
          await loadPeerNames(
            page.entries.map(({ target }) => target),
            call,
          );
        }
        return page;
      },
      () => identityCurrent(generation) && savedPanel.open,
      () => renderPage(generation, call),
    );
  }
  ++savedSelection;
  await model.load(query.value, model.state.cursor);
};
controller.refreshSaved = () => {
  if (savedPanel.open && !searchMain.hidden && !domById('search-area', HTMLElement).hidden) {
    controller.savedShown = controller.showSaved();
  }
};
const resetSaved = () => {
  ++savedRun;
  const previousModel = model;
  model = undefined;
  previousModel?.cancel();
  rendered = null;
  query.value = '';
  savedRows.replaceChildren();
  pageLabel.textContent = '';
  savedMessage('');
  previous.disabled = true;
  next.disabled = true;
  savedRefresh.disabled = false;
};
const closeSaved = () => {
  savedPanel.open = false;
  resetSaved();
};
query.addEventListener('input', () => {
  ++savedSelection;
  controller.savedShown = model ? model.load(query.value, null) : controller.showSaved();
});
previous.addEventListener('click', () => {
  ++savedSelection;
  controller.savedShown = model?.load(query.value, model.state.page?.previous ?? null);
});
next.addEventListener('click', () => {
  ++savedSelection;
  controller.savedShown = model?.load(query.value, model.state.page?.next ?? null);
});
savedPanel.addEventListener('toggle', () => {
  if (savedPanel.open) {
    if (!savedRefresh.disabled) {
      controller.savedShown = controller.showSaved();
    }
  } else {
    resetSaved();
  }
});
savedRefresh.addEventListener('click', () => {
  controller.savedShown = controller.showSaved();
});
document.addEventListener('dyapp:identity-change', () => {
  closeSaved();
  savedCall = invoke;
});
document.addEventListener('dyapp:area-change', (event) => {
  if (eventDetail(event) !== 'search-area') {
    closeSaved();
  }
});
