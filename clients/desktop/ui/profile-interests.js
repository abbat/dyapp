import { byId } from './dom.js';
import { dismissibleTag } from './dismissible-tag.js';
import { identityCurrent, identityState } from './identity-state.js';
import { strings } from './locale.js';

const input = byId('profile-interests', HTMLInputElement);
const list = byId('profile-interest-items', HTMLUListElement);
const add = byId('profile-interest-add', HTMLButtonElement);
/** @type {string[]} */
let items = [];
let revision = 0;
export const profileInterestItems = () => [...items];
export const profileInterestRevision = () => revision;

/** @param {string} tag @param {number} index */
const interestRow = (tag, index) =>
  dismissibleTag(tag, () => {
    showProfileInterests(items.filter((_, position) => position !== index));
    const remaining = list.querySelectorAll('button');
    (remaining[Math.min(index, remaining.length - 1)] || input).focus();
    notifyChange();
  });

const notifyChange = () => input.dispatchEvent(new Event('change', { bubbles: true }));

/** @param {readonly string[] | null | undefined} tags */
export const showProfileInterests = (tags) => {
  revision += 1;
  items = [...(tags || [])];
  list.replaceChildren(...items.map(interestRow));
  input.value = '';
  input.setCustomValidity('');
};

/** @param {(edit: {text: string, pasted: boolean}) => Promise<{interests: string[]}>} validate */
export const bindProfileInterestEdits = (validate) => {
  /** @param {string} text @param {boolean} pasted */
  const append = async (text, pasted) => {
    if (!text.trim()) {
      return;
    }
    const owner = identityState.generation;
    const current = ++revision;
    const pendingInput = input.value;
    const isCurrent = () =>
      current === revision && identityCurrent(owner) && pendingInput === input.value;
    try {
      const result = await validate({ text, pasted });
      if (!isCurrent()) {
        return;
      }
      showProfileInterests(result.interests);
      notifyChange();
    } catch {
      if (!isCurrent()) {
        return;
      }
      input.setCustomValidity(strings['profile.interestsInvalid']);
      input.reportValidity();
    }
  };
  add.addEventListener('click', () => void append(input.value, false));
  input.addEventListener('input', () => {
    revision += 1;
    input.setCustomValidity('');
  });
  input.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.isComposing) {
      return;
    }
    event.preventDefault();
    void append(input.value, false);
  });
  input.addEventListener('paste', (event) => {
    const text = event.clipboardData?.getData('text/plain');
    if (!text || !/[\r\n]/u.test(text)) {
      return;
    }
    event.preventDefault();
    void append(text, true);
  });
};
