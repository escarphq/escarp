// SPDX-License-Identifier: AGPL-3.0-only

import type { AssetId } from '#lib/features/documents/types.ts';
import type { LoadedArticleDocument } from '#lib/features/reader/loading.ts';
import type { ResolvedMedia } from '#lib/features/reader/media.ts';
import { developmentFixtureArticles } from './articles.ts';
import graniteDocument from './documents/granite.json';
import lakeBaikalDocument from './documents/lake-baikal.json';

function collectArticleMedia(slug: string, assetId: AssetId): Record<AssetId, ResolvedMedia> {
	const image = developmentFixtureArticles.find((article) => article.slug === slug)?.image;
	if (!image) return {};
	const { src, width, height, credit } = image;
	return { [assetId]: { src, width, height, credit } };
}

export const developmentFixtureDocuments: Readonly<Record<string, LoadedArticleDocument>> = {
	'lake-baikal': {
		document: lakeBaikalDocument,
		media: collectArticleMedia('lake-baikal', '01a28861-2e82-7795-bfc1-9fba96adcd2b')
	},
	granite: {
		document: graniteDocument,
		media: collectArticleMedia('granite', '01a28861-2ebc-7923-8300-5ee6bcd9d393')
	}
};
