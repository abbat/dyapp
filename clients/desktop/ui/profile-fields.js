import { byId as domById } from './dom.js';
import { locale, strings } from './locale.js';

/** @typedef {{ field: number, key: string, ordered: boolean, choices: { code: number, key: string }[] }} PickerScale */
/**
 * @typedef {{ name: string, gender: number, orientation: number, relationshipGoal: number,
 *   rolePreference: number, careerAmbition: number, financialPhilosophy: number,
 *   employmentStatus: number, fitnessLevel: number, zodiac: number,
 *   birthYear: number | null, birthMonth: number | null, birthDay: number | null,
 *   height: number | null, about: string, interests: string[], smoking: number,
 *   drinking: number, tattoos: number, maritalStatus: number, pets: number,
 *   country: string, place: string, seekingGenders: number[], seekingAgeFrom: number | null,
 *   seekingAgeTo: number | null, notLooking: boolean, photos: number[][] }} ProfileDraft
 * @typedef {{ birthYear: string, birthMonth: string, birthDay: string, height: string,
 *   interests: string[], interestEdit?: {text: string, pasted: boolean}, seekingGenders: string[], seekingAgeFrom: string,
 *   seekingAgeTo: string, notLooking: boolean }} ProfileTextInput
 * @typedef {Pick<ProfileDraft, 'birthYear' | 'birthMonth' | 'birthDay' | 'height' |
 *   'interests' | 'seekingGenders' | 'seekingAgeFrom' | 'seekingAgeTo' | 'notLooking'>} ProfileParsedInput
 * @typedef {'name' | 'height' | 'about' | 'interests' | 'smoking' | 'drinking' | 'tattoos' |
 *   'maritalStatus' | 'pets' | 'country' | 'place' | 'seekingGenders' | 'seekingAgeFrom' |
 *   'seekingAgeTo' | 'notLooking'} DefaultedDraftFields
 * @typedef {Omit<ProfileDraft, DefaultedDraftFields | 'photos'> &
 *   Partial<Pick<ProfileDraft, DefaultedDraftFields>>} ProfileDraftInput
 * @typedef {{ draft: ProfileDraft, published: number, ages: [number, number] | null,
 *   problem: 'notAttested' | 'invalidBirthDate' | 'underage' | null,
 *   searchMinutes: number | null, hidden: boolean, photoRevision: number[], maxProfilePhotos: number, publicationPending: boolean, cancellablePublication?: number[] | null, publicationRevision?: number[] | null, company: string }} ProfileView
 */
/** @type {PickerScale[]} */
export let scaleFields = [];
/** @param {PickerScale[]} scales */
export const setScaleFields = (scales) => {
  scaleFields = scales;
};
/** @param {string} key */
const camel = (key) => key.replace(/_(?<letter>[a-z])/gu, (_, letter) => letter.toUpperCase());
const scaleKeys = /** @type {const} */ ([
  'gender',
  'orientation',
  'relationshipGoal',
  'rolePreference',
  'careerAmbition',
  'financialPhilosophy',
  'employmentStatus',
  'fitnessLevel',
  'zodiac',
  'smoking',
  'drinking',
  'tattoos',
  'maritalStatus',
  'pets',
]);
/** @param {string} key */
export const scaleKey = (key) => {
  const name = camel(key);
  const field = scaleKeys.find((candidate) => candidate === name);
  if (!field) {
    throw new Error(`Unknown profile scale: ${key}`);
  }
  return field;
};
/** @param {string} code */
export const countryName = (code) =>
  new Intl.DisplayNames([locale], { type: 'region' }).of(code) ?? code;

// A reversed range is explained at its upper field before anything is sent.
/** @param {string} from @param {string} to */
export const checkRange = (from, to) => {
  const [low, high] = [domById(from, HTMLInputElement).value, domById(to, HTMLInputElement).value];
  domById(to, HTMLInputElement).setCustomValidity(
    low && high && Number(low) > Number(high) ? strings['search.rangeReversed'] : '',
  );
};
