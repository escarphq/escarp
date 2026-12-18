// SPDX-License-Identifier: AGPL-3.0-only

import alphaTester from './icons/alpha-tester.svg';
import betaTester from './icons/beta-tester.svg';
import bot from './icons/bot.svg';
import developer from './icons/developer.svg';
import distinguishedContributor from './icons/distinguished-contributor.svg';
import earlyContributor from './icons/early-contributor.svg';
import founder from './icons/founder.svg';
import foundingContributor from './icons/founding-contributor.svg';
import foundingDeveloper from './icons/founding-developer.svg';
import foundingSupporter from './icons/founding-supporter.svg';
import moderator from './icons/moderator.svg';
import patron from './icons/patron.svg';
import researcher from './icons/researcher.svg';
import staff from './icons/staff.svg';
import studioCreator from './icons/studio-creator.svg';
import supporter from './icons/supporter.svg';
import translator from './icons/translator.svg';
import widgetDeveloper from './icons/widget-developer.svg';

const BADGE_ICONS: ReadonlyMap<string, string> = new Map([
	['founder', founder],
	['staff', staff],
	['developer', developer],
	['moderator', moderator],
	['bot', bot],
	['founding_contributor', foundingContributor],
	['early_contributor', earlyContributor],
	['founding_developer', foundingDeveloper],
	['alpha_tester', alphaTester],
	['beta_tester', betaTester],
	['distinguished_contributor', distinguishedContributor],
	['studio_creator', studioCreator],
	['researcher', researcher],
	['widget_developer', widgetDeveloper],
	['translator', translator],
	['supporter', supporter],
	['patron', patron],
	['founding_supporter', foundingSupporter]
]);

export function findBadgeIcon(badgeId: string): string | null {
	return BADGE_ICONS.get(badgeId) ?? null;
}
