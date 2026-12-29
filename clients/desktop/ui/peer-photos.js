import { byId as domById, query as domQuery } from './dom.js';
import { drawPhoto, setAvatarPhoto } from './chat-photos.js';
import { invoke } from './ipc.js';
import { identityCurrent, identityState } from './identity-state.js';
import { strings } from './locale.js';
import { shortPeerId } from './peer-labels.js';
import { viewStatus } from './search.js';
export const controller = {};
/** @type {Promise<boolean | undefined> | undefined} */
controller.peerPhotoChosen = undefined;
/** @type {Promise<void> | undefined} */
controller.peerPhotoLoaded = undefined;

// Other people's photos. Lists ask for thumbnails and the profile view for full images, through a
// memory cache in the desktop core. Whatever fails leaves the letters, and the next view retries.
const PEER_PHOTO_SIDE = 1600;
const PEER_PHOTO_BATCH = 256;
const viewMain = domQuery(document, '#view-photos .main', HTMLElement);
const viewThumbs = domQuery(document, '#view-photos .thumbs', HTMLElement);
const viewLoad = domById('view-photo-load', HTMLButtonElement);
let viewPhotoRun = 0;
/** @type {() => boolean | undefined | Promise<boolean | undefined>} */
let loadViewPhoto = () => undefined;

/** @param {boolean} full @param {number[][]} hashes @param {import('./ipc.js').Invoke} call */
const fetchPeerPhotos = async (hashes, full, call) => {
  try {
    await call('fetch_peer_photos', { hashes, full });
  } catch {
    // The drawing below finds nothing and keeps the letters.
  }
};
/** @param {number[]} hash @param {import('./ipc.js').Invoke} call */
const peerCanvas = async (hash, call) => {
  const canvas = document.createElement('canvas');
  try {
    await drawPhoto(canvas, await call('peer_photo', { hash }), 'image/jpeg', PEER_PHOTO_SIDE);
    return canvas;
  } catch {
    return null;
  }
};
/** @param {import('./ipc.js').Invoke} call */
const peerPhotoAuto = async (call) => {
  try {
    return (await call('peer_photo_auto')) === true;
  } catch {
    return false;
  }
};
/** @param {number} index @param {number} count */
const peerPhotoLabel = (index, count) =>
  strings['profile.photoLabel'].replace('{n}', String(index + 1)).replace('{count}', String(count));

// shortcut: the liked list redraws on each mail pass with news, so a missing thumbnail connects
// again then; remember misses here if that shows up in traffic.
/** @param {{ draft: { photos?: number[][] } }[]} found @param {HTMLElement[]} cards */
controller.showCardPhotos = async (found, cards, call = invoke) => {
  const wanted = found
    .map((item, index) => ({ hash: item.draft.photos?.[0] ?? [], card: cards[index] }))
    .filter(({ hash }) => hash.length);
  const generation = identityState.generation;
  for (let start = 0; start < wanted.length; start += PEER_PHOTO_BATCH) {
    const batch = wanted.slice(start, start + PEER_PHOTO_BATCH);
    await fetchPeerPhotos(
      batch.map(({ hash }) => hash),
      false,
      call,
    );
    if (!identityCurrent(generation)) {
      return;
    }
    await Promise.all(
      batch.map(async ({ hash, card }) => {
        const canvas = await peerCanvas(hash, call);
        if (identityCurrent(generation)) {
          setAvatarPhoto(domQuery(card, '.avatar', HTMLElement), canvas);
        }
      }),
    );
    if (!identityCurrent(generation)) {
      return;
    }
  }
};

/**
 * @param {number} index @param {string} letters
 * @param {HTMLCanvasElement | null} canvas
 * @param {number} count
 */
const thumbButton = (canvas, index, count, letters) => {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'avatar';
  const label = peerPhotoLabel(index, count);
  // The name must hold any text on the button, so the letters stay only in place of a photo.
  button.setAttribute('aria-label', canvas ? label : `${letters}: ${label}`);
  if (canvas) {
    button.append(canvas);
  } else {
    button.textContent = letters;
  }
  return button;
};

// Returns undefined when another choice takes over, otherwise whether the full image is showing.
/** @param {{ thumbnails: number[][], originals: number[][], buttons: HTMLButtonElement[],
 *   showMain: (canvas: HTMLCanvasElement | null, index?: number) => void,
 *   auto: boolean, call: import('./ipc.js').Invoke }} options */
const foundPhotoChoice = ({ thumbnails, originals, buttons, showMain, auto, call }) => {
  /** @param {boolean} load @param {number} index */
  const choose = async (index, load) => {
    const choice = ++viewPhotoRun;
    const current = () => choice === viewPhotoRun;
    buttons.forEach((button, at) => {
      if (at === index) {
        button.setAttribute('aria-current', 'true');
      } else {
        button.removeAttribute('aria-current');
      }
    });
    const thumbnail = await peerCanvas(thumbnails[index], call);
    if (!current()) {
      return;
    }
    showMain(thumbnail, index);
    const hash = originals[index] ?? [];
    if (hash.length === 0) {
      viewLoad.hidden = true;
      return false;
    }
    let full = await peerCanvas(hash, call);
    if (!full && load) {
      await fetchPeerPhotos([hash], true, call);
      full = await peerCanvas(hash, call);
    }
    if (!current()) {
      return;
    }
    if (full) {
      showMain(full, index);
    }
    viewLoad.hidden = Boolean(full) || auto;
    loadViewPhoto = () => choose(index, true);
    return Boolean(full);
  };

  return choose;
};

/** @param {import('./ipc.js').FoundProfile} found */
controller.showFoundPhotos = async (found, call = invoke) => {
  const letters = shortPeerId(found.peerId).slice(1, 3);
  const thumbnails = found.draft.photos ?? [];
  const originals = found.fullPhotos ?? [];
  const count = thumbnails.length;
  /** @param {HTMLCanvasElement | null} canvas @param {number | undefined} [index] */
  const showMain = (canvas, index = 0) => {
    if (canvas) {
      viewMain.replaceChildren(canvas);
      viewMain.setAttribute('role', 'img');
      viewMain.setAttribute('aria-label', peerPhotoLabel(index, count));
      viewMain.removeAttribute('aria-hidden');
    } else {
      viewMain.textContent = letters;
      viewMain.removeAttribute('role');
      viewMain.removeAttribute('aria-label');
      viewMain.setAttribute('aria-hidden', 'true');
    }
  };
  // Runs before the first await, so the last profile's photo never shows under this name.
  const first = ++viewPhotoRun;
  showMain(null);
  viewThumbs.replaceChildren();
  viewLoad.hidden = true;
  if (!count) {
    return;
  }
  await fetchPeerPhotos(thumbnails, false, call);
  const [auto, canvases] = await Promise.all([
    peerPhotoAuto(call),
    Promise.all(thumbnails.map((hash) => peerCanvas(hash, call))),
  ]);
  if (first !== viewPhotoRun) {
    return;
  }
  const buttons = canvases.map((canvas, index) => thumbButton(canvas, index, count, letters));
  const choose = foundPhotoChoice({ thumbnails, originals, buttons, showMain, auto, call });
  buttons.forEach((button, index) => {
    button.addEventListener('click', () => {
      controller.peerPhotoChosen = choose(index, auto);
    });
  });
  if (count > 1) {
    viewThumbs.replaceChildren(...buttons);
  }
  await choose(0, auto);
};

viewLoad.addEventListener('click', () => {
  controller.peerPhotoLoaded = (async () => {
    viewStatus.textContent = '';
    viewLoad.disabled = true;
    viewLoad.textContent = strings['view.photoLoading'];
    const shown = await loadViewPhoto();
    viewLoad.disabled = false;
    viewLoad.textContent = strings['view.photoLoad'];
    if (shown) {
      viewMain.focus();
    } else if (shown === false) {
      viewStatus.textContent = strings['view.photoFailed'];
      viewLoad.focus();
    }
  })();
});
