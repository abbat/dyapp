import { installIdentifiers } from '../ui/identifiers.js';
import { installCollections } from './collection-fixture.js';
import './forward-state.js';
import './profile-choice-fixture.js';

installIdentifiers(window.strings);
installCollections(window.strings);
window.searchRecoveryReady = import('./search-recovery-fixture.js').then((module) =>
  module.showSearchRecoveryFixture(),
);
