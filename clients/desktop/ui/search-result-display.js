import { strings } from './locale.js';
import { scaleFields } from './profile-fields.js';

/** @typedef {import('./ipc.js').FoundProfile & { place: string }} FoundWithPlace */
/** @param {import('./ipc.js').SearchFailure} failure */
export const failureText = (failure) => {
  const text = strings[`search.failure.${failure.kind}`];
  return failure.kind === 'rateLimited'
    ? text.replace('{seconds}', String(Math.ceil(failure.retryAfterMs / 1000)))
    : text;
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
