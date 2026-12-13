import { strings } from './locale.js';
import { scaleFields } from './profile-fields.js';

/** @typedef {import('./ipc.js').FoundProfile & { place: string }} FoundWithPlace */
/** @param {import('./ipc.js').SearchFailure} failure */
const failureText = (failure) => {
  const text = strings[`search.failure.${failure.kind}`];
  return failure.kind === 'rateLimited'
    ? text.replace('{seconds}', String(Math.ceil(failure.retryAfterMs / 1000)))
    : text;
};
/** @param {import('./ipc.js').SearchResults} result @param {number} count */
export const searchPresentation = (result, count) => {
  const failures = result.failures.map(failureText).join('\n');
  if (count === 0 && result.failures.some(({ kind }) => kind === 'noNodes')) {
    return {
      status: 'search.failed',
      detail: '',
      error: 'search.failure.noNodes',
      empty: false,
      failures,
    };
  }
  if (result.partial || result.failures.length) {
    return {
      status: 'search.partial',
      detail: String(count),
      error: 'search.partialError',
      empty: count === 0,
      failures,
    };
  }
  return count === 0
    ? { status: 'search.empty', detail: '', error: null, empty: true, failures }
    : { status: 'search.results', detail: String(count), error: null, empty: false, failures };
};

// The core's possible age today, a range while the birthday may be ahead.
/** @param {[number, number] | null | undefined} age */
const ageText = (age) => (!age ? '' : age[0] === age[1] ? String(age[0]) : `${age[0]}–${age[1]}`);
/** @param {import('./profile-fields.js').ProfileDraft} draft */
const genderText = (draft) => {
  const scale = scaleFields.find((field) => field.key === 'gender');
  const option = scale?.choices.find((choice) => choice.code === draft.gender);
  return option ? strings[`profile.value.gender.${option.key}`] : '';
};
/** @param {FoundWithPlace} found */
export const summaryText = (found) =>
  [genderText(found.draft), ageText(found.age), found.place].filter(Boolean).join(' · ');

/** @param {FoundWithPlace[]} previousRows @param {FoundWithPlace[]} found */
export const mergeSearchRows = (previousRows, found) => {
  const rows = new Map(previousRows.map((item) => [item.peerId, item]));
  for (const item of found) {
    const previous = rows.get(item.peerId);
    if (!previous || previous.version < item.version) rows.set(item.peerId, item);
  }
  return [...rows.values()];
};
