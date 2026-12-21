// SPDX-License-Identifier: AGPL-3.0-only

import { error, redirect } from '@sveltejs/kit';
import {
	createArticleReference,
	resolveComparisonPath,
	resolveHistoryPath
} from '#lib/features/articles/address.ts';
import { isUuid, loadRevisionPage, requireLoaded } from '#lib/features/articles/api.ts';
import { redirectToCurrentPath } from '#lib/features/articles/redirect-to-current.ts';
import { loadComparedVersions } from '#lib/features/comparison/api.ts';
import { createFragmentDocument, listFigures } from '#lib/features/comparison/fragments.ts';
import { resolveDocumentMedia } from '#lib/features/media/document-media.ts';
import type { PageLoadEvent } from './$types';

export async function load(event: PageLoadEvent) {
	const { params, url, fetch } = event;
	const from = url.searchParams.get('from') || undefined;
	const to = url.searchParams.get('to') || undefined;
	if ([from, to].some((version) => version !== undefined && !isUuid(version))) {
		error(404, 'Version not found');
	}
	if (to === undefined) redirect(307, resolveHistoryPath(params, undefined, { from }));

	const reference = createArticleReference(params);
	const [loaded, newestPage] = await Promise.all([
		loadComparedVersions(fetch, reference, { from, to }),
		loadRevisionPage(fetch, reference, null)
	]);
	const comparison = requireLoaded(loaded);
	const { article } = comparison;
	redirectToCurrentPath(event, resolveComparisonPath(article, { from, to }), url.search);
	if (comparison.from && isNewer(comparison.from.createdAt, comparison.to.createdAt)) {
		redirect(
			307,
			resolveComparisonPath(article, { from: comparison.to.id, to: comparison.from.id })
		);
	}

	const { headRevisionId, revisions } = requireLoaded(newestPage);
	return {
		comparison,
		headRevisionId,
		nextRevisionId: revisions.find(({ parentId }) => parentId === comparison.to.id)?.id ?? null,
		media: await resolveDocumentMedia(
			fetch,
			createFragmentDocument(listFigures(comparison.changes))
		)
	};
}

function isNewer(timestamp: string, reference: string): boolean {
	return Date.parse(timestamp) > Date.parse(reference);
}
