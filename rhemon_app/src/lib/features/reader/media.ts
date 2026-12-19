// SPDX-License-Identifier: AGPL-3.0-only

import type { ImageCredit } from '#lib/features/articles/types.ts';
import type { AssetId } from '#lib/features/documents/types.ts';

export interface MediaSource {
	url: string;
	width: number;
}

export interface ResolvedMedia {
	src: string;
	width: number;
	height: number;
	credit?: ImageCredit;
	sources?: readonly MediaSource[];
}

export type MediaProblem =
	'removed' | 'missing' | 'unavailable' | 'loading' | 'processing' | 'failed';

export type MediaResolver = (assetId: AssetId) => ResolvedMedia | undefined;

export type MediaProblemResolver = (assetId: AssetId) => MediaProblem | undefined;
