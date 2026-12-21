// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleDocument, SourceId } from '#lib/features/documents/types.ts';
import type { CitationLabeler } from '#lib/features/studio/text/convert.ts';
import { numberSources } from './sources.ts';

const NUMBER_SEPARATOR = ', ';

export function createCitationLabeler(document: ArticleDocument): CitationLabeler {
	const numbers = numberSources(document);
	return (citation) => {
		const sources: unknown = citation.sources;
		if (!Array.isArray(sources)) return '';
		return sources
			.map((source) => numbers.get(source as SourceId))
			.filter((number) => number !== undefined)
			.join(NUMBER_SEPARATOR);
	};
}
