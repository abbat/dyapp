import { profileForm } from './profile-form.js';
import { strings } from './locale.js';

/** @param {HTMLSelectElement} select @param {readonly string[]} countries */
export const showSearchCountries = (select, countries) => {
  const previous = select.value;
  const options = profileForm.countryOptions(countries);
  options[0].textContent = strings['search.any'];
  select.replaceChildren(...options);
  select.value = previous;
};
