// SPDX-License-Identifier: AGPL-3.0-only

import type { ImageCredit } from '#lib/features/articles/types.ts';
import type { AssetId } from '#lib/features/documents/types.ts';

export interface ResolvedMedia {
	src: string;
	width: number;
	height: number;
	credit: ImageCredit;
}

export type MediaResolver = (assetId: AssetId) => ResolvedMedia | undefined;
