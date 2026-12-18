// SPDX-License-Identifier: AGPL-3.0-only

import bot from './icons/bot.svg';
import distinguishedContributor from './icons/distinguished-contributor.svg';
import foundingContributor from './icons/founding-contributor.svg';
import foundingSupporter from './icons/founding-supporter.svg';
import moderator from './icons/moderator.svg';
import staff from './icons/staff.svg';
import studioCreator from './icons/studio-creator.svg';
import summit from './icons/summit.svg';
import translator from './icons/translator.svg';
import widgetDeveloper from './icons/widget-developer.svg';

const BADGE_ICONS: ReadonlyMap<string, string> = new Map([
	['staff', staff],
	['moderator', moderator],
	['bot', bot],
	['founding_contributor', foundingContributor],
	['founding_supporter', foundingSupporter],
	['distinguished_contributor', distinguishedContributor],
	['studio_creator', studioCreator],
	['widget_developer', widgetDeveloper],
	['translator', translator],
	['summit', summit]
]);

export function findBadgeIcon(badgeId: string): string | null {
	return BADGE_ICONS.get(badgeId) ?? null;
}
