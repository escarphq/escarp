// SPDX-License-Identifier: AGPL-3.0-only

export const HELP_MESSAGES = {
	name: 'Help Center',
	description: 'Guides, answers and policies for reading and using Escarp.',
	breadcrumbs: 'Breadcrumbs',
	backToEncyclopedia: 'Back to the encyclopedia',
	home: {
		heading: 'How can we help?',
		plannedTopics: (titles: string) =>
			`Guides on ${titles} will follow as these parts of Escarp become available.`
	},
	topic: {
		otherTopics: 'Other topics'
	},
	document: {
		contents: 'Contents',
		updated: 'Last updated on',
		related: 'Related articles'
	},
	policies: {
		draft: 'Draft',
		noneInForceTitle: 'No policy is in force yet',
		noneInForceText:
			'The documents below are drafts. They describe the intended direction and can still change.',
		draftTitle: 'This policy is a draft',
		draftText: 'It is not in force yet and can still change.'
	},
	search: {
		label: 'Search the Help Center',
		documentTitle: (query: string) => (query ? `${query} – Search` : 'Search'),
		resultCount: (count: number, query: string) =>
			`${count} ${count === 1 ? 'result' : 'results'} for “${query}”`,
		noResults: (query: string) => `No results for “${query}”`,
		noResultsHint: 'Check the spelling, try fewer or more general words, or browse the topics.',
		emptyQuery: 'Enter a search term, or browse the topics.',
		browseTopics: 'Browse all topics'
	},
	errors: {
		notFoundTitle: 'Help page not found',
		notFoundText:
			'The Help Center has no page at this address. It may have been moved, or it has not been written yet.',
		unexpectedTitle: 'Something went wrong',
		unexpectedText: 'An unexpected error occurred. Try again in a moment.',
		goToHelp: 'Go to the Help Center'
	}
} as const;

const listFormatter = new Intl.ListFormat('en', { type: 'conjunction' });

export function formatTitleList(titles: readonly string[]): string {
	return listFormatter.format(titles);
}
