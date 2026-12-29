import { all as domAll, byId as domById } from './dom.js';
import { statusMessage } from './app.js';
import { copyFrom } from './clipboard.js';
import { identityState, identityCurrent } from './identity-state.js';
import { invoke } from './ipc.js';
import { strings } from './locale.js';
import { excludedCompanies, resetEmployerFilter } from './search-employers.js';
import { showSearchCountries } from './search-countries.js';
import {
  mergeSearchRows,
  searchFailurePresentation,
  searchPresentation,
} from './search-result-display.js';
import { loadPeerNames } from './peer-names.js';
import { controller as peerPhotosController } from './peer-photos.js';
import { placePicker } from './places.js';
import * as profileFieldsModule from './profile-fields.js';
import {
  blockViewed,
  cameraPending,
  closeFound,
  confirmContact,
  copySafety,
  drawContactQr,
  loadSafety,
  openFound,
  profileView,
  removeMark,
  resultCard,
  searchMain,
  sendLike,
  sendPass,
  viewStatus,
  viewed,
  withPlaces,
  controller as contactController,
} from './search-contact.js';
/** @type {typeof contactController} */
export const controller = contactController;
/** @type {Promise<void> | undefined} */
controller.favoriteShown = undefined;
/** @type {Promise<void> | undefined} */
controller.peerPhotosShown = undefined;
/** @type {Promise<void> | undefined} */
controller.likeDone = undefined;
/** @type {Promise<void> | undefined} */
controller.passDone = undefined;
/** @type {Promise<boolean> | undefined} */
controller.safetyClearDone = undefined;
/** @type {Promise<void> | undefined} */
controller.safetyCopied = undefined;
/** @type {Promise<void> | undefined} */
controller.safetyDone = undefined;
/** @type {Promise<void> | undefined} */
controller.confirmDone = undefined;
/** @type {Promise<void> | undefined} */
controller.cameraDone = undefined;
/** @type {Promise<void> | undefined} */
controller.scanQrDone = undefined;
/** @type {Promise<void> | undefined} */
controller.blockDone = undefined;
/** @type {Promise<void> | undefined} */
controller.searchDone = undefined;
/** @type {Promise<void> | undefined} */
controller.profileViewDone = undefined;
/** @type {{ stream: MediaStream | null }} */
export { cameraState } from './search-contact.js';

// The Search area imports its identity, navigation, place and status helpers.
// A verified sample from the active network's search nodes. The query stays in the form, and
// filters appear only for fields every reached node offers and the client re-checks.
const searchForm = domById('search', HTMLFormElement);
const searchRetry = domById('search-retry', HTMLButtonElement);
const searchAgain = domById('search-again', HTMLButtonElement);
const searchResults = domById('search-results', HTMLDivElement);
const searchCountry = domById('search-country', HTMLSelectElement);
const searchCountryCode = () => searchCountry.value.trim().toUpperCase();
const searchPlace = placePicker(
  searchCountry,
  domById('search-place', HTMLInputElement),
  domById('search-places', HTMLDataListElement),
  searchCountryCode,
);
let searchBusy = false;
let searchRevision = 0;
let searchRequest = 0;
/** @typedef {import('./search-contact.js').FoundWithPlace} FoundWithPlace */
/** @type {FoundWithPlace[]} */
let searchRows = [];
const searchMore = domById('search-more-results', HTMLButtonElement);
/** Field numbers of the last results; the core builds conditions only for these. @type {number[]} */
let lastOffered = [];
/** @param {string} key */
const searchMessage = (key, detail = '') =>
  statusMessage(domById('search-status', HTMLParagraphElement), 'search-open-network', key, detail);
// Hidden filters are disabled, so they neither block validation nor reach the query.
/** @param {HTMLDivElement} element @param {boolean} shown */
const showFilter = (element, shown) => {
  element.hidden = !shown;
  for (const input of domAll(element, 'input, select', HTMLInputElement, HTMLSelectElement)) {
    input.disabled = !shown || searchBusy;
  }
};
/** @param {number[]} offered @param {Partial<import('./ipc.js').SearchFilters>} filters @param {readonly string[] | null} countries */
const showSearchFilters = (offered, filters = {}, countries = null) => {
  lastOffered = offered;
  if (countries) {
    showSearchCountries(searchCountry, countries);
  }
  const scales = domById('search-scales', HTMLDivElement);
  const kept = new Map(
    [...scales.querySelectorAll('select')].map((select) => [select.id, select.value]),
  );
  scales.replaceChildren(
    ...profileFieldsModule.scaleFields
      .filter((scale) => offered.includes(scale.field))
      .map((scale) => {
        const label = document.createElement('label');
        const select = document.createElement('select');
        select.id = `search-${scale.key}`;
        select.dataset.key = scale.key;
        label.htmlFor = select.id;
        label.textContent = strings[`profile.field.${scale.key}`];
        const any = document.createElement('option');
        any.value = '0';
        any.textContent = strings['search.any'];
        select.append(
          any,
          ...scale.choices.map((choice) => {
            const option = document.createElement('option');
            option.value = String(choice.code);
            option.textContent = strings[`profile.value.${scale.key}.${choice.key}`];
            return option;
          }),
        );
        select.value = kept.get(select.id) || '0';
        const row = document.createElement('div');
        row.className = 'field';
        row.append(label, select);
        return row;
      }),
  );
  for (const element of domAll(document, '[data-filter-age]', HTMLDivElement)) {
    showFilter(element, Boolean(filters.age));
  }
  for (const element of domAll(document, '[data-filter-height]', HTMLDivElement)) {
    showFilter(element, Boolean(filters.height));
  }
  showFilter(domById('search-interest-row', HTMLDivElement), Boolean(filters.interest));
  showFilter(domById('search-country-row', HTMLDivElement), Boolean(filters.country));
  showFilter(domById('search-place-row', HTMLDivElement), Boolean(filters.place));
  showFilter(scales, true);
  showFilter(domById('search-mutual-row', HTMLDivElement), Boolean(filters.mutual));
  domById('search-filters', HTMLDivElement).hidden = offered.length === 0;
};
// The form's raw values; the core trims, checks and turns them into node conditions.
/** @returns {import('./ipc.js').SearchQuery} */
const searchQuery = () => {
  /** @param {string} id */
  const filled = (id) => {
    const input = domById(id, HTMLElement);
    if (!(input instanceof HTMLInputElement || input instanceof HTMLSelectElement)) {
      throw new Error('Expected a search input or select');
    }
    return input.disabled ? '' : input.value;
  };
  const picked = Object.fromEntries(
    [...domAll(document, '#search-scales select:enabled', HTMLSelectElement)]
      .filter((select) => select.value !== '0')
      .map((select) => [select.dataset.key, Number(select.value)]),
  );
  const place = filled('search-place').trim() ? searchPlace.id() : '';
  const mutual = domById('search-mutual', HTMLInputElement);
  return {
    offered: lastOffered,
    picked,
    country: filled('search-country') && searchCountryCode(),
    interest: filled('search-interest'),
    place: place ? Number(place) : null,
    ageMin: filled('search-age-min'),
    ageMax: filled('search-age-max'),
    heightMin: filled('search-height-min'),
    heightMax: filled('search-height-max'),
    employer: /** @type {import('./ipc.js').EmployerChoice} */ (
      domById('search-employer', HTMLSelectElement).value
    ),
    company: domById('search-company', HTMLInputElement).value,
    excludedCompanies: excludedCompanies(),
    limit: 0,
    mutual: mutual.checked && !mutual.disabled,
  };
};
// Cards show the letters of the short ID until `showCardPhotos` draws over them; nothing marks a
const searchError = domById('search-error', HTMLDivElement);
/** @param {string} key @param {string} details */
const showSearchError = (key, details) => {
  searchRetry.hidden = key === 'search.offline';
  domById('search-error-text', HTMLParagraphElement).textContent = strings[key];
  domById('search-failures', HTMLPreElement).textContent = details;
  searchError.hidden = false;
};
copyFrom(
  domById('copy-search-details', HTMLButtonElement),
  domById('search-failures', HTMLPreElement),
);
// Loading blocks repeated requests, not navigation.
/** @param {boolean} busy */
const setSearchBusy = (busy) => {
  searchBusy = busy;
  domById('search-loading', HTMLDivElement).hidden = !busy;
  for (const button of searchForm.querySelectorAll('button')) {
    button.disabled = busy;
  }
  for (const input of domAll(searchForm, 'input, select', HTMLInputElement, HTMLSelectElement)) {
    const hidden = input.closest('[hidden]');
    input.disabled = busy || Boolean(hidden && searchForm.contains(hidden));
  }
};
const clearSearch = () => {
  searchError.hidden = true;
  domById('search-empty', HTMLDivElement).hidden = true;
  searchResults.replaceChildren();
  searchAgain.hidden = true;
  searchMore.hidden = true;
};
/** @param {import('./ipc.js').SearchResults} result @param {FoundWithPlace[]} found @param {import('./ipc.js').Invoke} call @param {readonly string[] | null} countries */
const renderSearchResults = (result, found, call, countries) => {
  showSearchFilters(result.offered, result.filters, countries);
  searchResults.replaceChildren(
    ...found.map((item, index) => resultCard(item, `result-${index + 1}`)),
  );
  peerPhotosController.showCardPhotos(
    found,
    [...domAll(searchResults, ':scope > *', HTMLElement)],
    call,
  );
  const { status, detail, error, empty, failures } = searchPresentation(result, found.length);
  searchMessage(status, detail);
  if (error) {
    showSearchError(error, failures);
  }
  domById('search-empty', HTMLDivElement).hidden = !empty;
  searchAgain.hidden = found.length === 0;
};
// The core's range errors are explained at the upper field of the reversed range.
const rangeFields = /** @type {Record<string, string>} */ ({
  'invalid search age': 'search-age-max',
  'invalid search height': 'search-height-max',
});
// What the search area shows, put back when the core refuses a reversed range before any network work.
const shownSearch = () => {
  const status = domById('search-status', HTMLParagraphElement);
  const elements = [status, domById('search-open-network', HTMLElement), searchAgain];
  const empty = domById('search-empty', HTMLDivElement);
  const text = status.textContent;
  const hidden = [...elements, empty].map((element) => element.hidden);
  const results = [...searchResults.children];
  return () => {
    status.textContent = text;
    for (const [index, element] of [...elements, empty].entries()) {
      element.hidden = hidden[index];
    }
    searchResults.replaceChildren(...results);
  };
};
// A reversed range is explained at its upper field once the form is enabled again, since
// disabled fields are not validated.
/** @param {string} field @param {() => void} restore */
const showRangeError = (field, restore) => {
  setSearchBusy(false);
  restore();
  domById(field, HTMLInputElement).setCustomValidity(strings['search.rangeReversed']);
  searchForm.reportValidity();
};
/** @param {string} code */
const showSearchFailure = (code) => {
  const { status, error, details } = searchFailurePresentation(code);
  searchMessage(status, '');
  showSearchError(error, details);
};
/** @param {boolean} nextPage */
const canSearch = (nextPage) => nextPage || searchForm.reportValidity();
const runSearch = async (call = invoke, nextPage = false) => {
  for (const id of Object.values(rangeFields)) {
    domById(id, HTMLInputElement).setCustomValidity('');
  }
  if (searchBusy || !canSearch(nextPage)) {
    return;
  }
  const generation = identityState.generation;
  const revision = ++searchRevision;
  const current = () => revision === searchRevision && identityCurrent(generation);
  // Read before the busy form disables its fields, which the query then leaves out.
  if (!nextPage) {
    searchRequest = revision;
    searchRows = [];
  }
  const query = { ...searchQuery(), request: searchRequest, nextPage };
  const restore = shownSearch();
  closeFound();
  clearSearch();
  setSearchBusy(true);
  searchMessage('search.loading');
  try {
    // The core builds the conditions and refuses a reversed range before any network work.
    const [result, countries] = await Promise.all([
      call('search_profiles', { query }),
      call('place_countries'),
    ]);
    if (!current()) {
      return;
    }
    const found = await withPlaces(result.profiles);
    if (!current()) {
      return;
    }
    await loadPeerNames(
      found.map((item) => item.peerId),
      call,
    );
    if (!current()) {
      return;
    }
    searchRows = mergeSearchRows(searchRows, found);
    renderSearchResults(result, searchRows, call, countries);
    searchMore.hidden = !result.hasMore;
  } catch (error) {
    if (!current()) {
      return;
    }
    const field = rangeFields[String(error)];
    if (field) {
      showRangeError(field, restore);
    } else {
      showSearchFailure(String(error));
    }
  } finally {
    if (current()) {
      setSearchBusy(false);
    }
  }
};
domById('search-cancel', HTMLButtonElement).addEventListener('click', () => {
  if (!searchBusy) {
    return;
  }
  searchRevision += 1;
  setSearchBusy(false);
  searchMessage('search.idle');
  domById('run-search', HTMLButtonElement).focus();
});
searchMore.addEventListener('click', () => {
  controller.searchDone = runSearch(invoke, true);
});
controller.resetSearch = () => {
  searchRevision += 1;
  searchRows = [];
  setSearchBusy(false);
  searchForm.reset();
  resetEmployerFilter();
  searchPlace.set(null);
  showSearchFilters([], {});
  closeFound();
  clearSearch();
  searchMessage('search.idle');
};
searchForm.addEventListener('submit', (event) => {
  event.preventDefault();
  controller.searchDone = runSearch();
});
for (const button of [searchRetry, searchAgain]) {
  button.addEventListener('click', () => {
    controller.searchDone = runSearch();
  });
}

export {
  blockViewed,
  cameraPending,
  clearSearch,
  closeFound,
  confirmContact,
  copySafety,
  drawContactQr,
  loadSafety,
  openFound,
  profileView,
  removeMark,
  resultCard,
  runSearch,
  searchBusy,
  searchMain,
  searchQuery,
  searchResults,
  sendLike,
  sendPass,
  showSearchFilters,
  viewStatus,
  viewed,
  withPlaces,
};
