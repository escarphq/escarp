// SPDX-License-Identifier: AGPL-3.0-only

export interface ImageCredit {
	author: string;
	license: string;
	licenseUrl?: string;
	sourceUrl?: string;
	changes?: string;
}

export interface ArticleImage {
	src: string;
	alt: string;
	width: number;
	height: number;
	credit: ImageCredit;
}

export interface ArticleSummary {
	slug: string;
	title: string;
	description: string;
	summary: string;
	subject: string;
	updatedAt: string;
	image?: ArticleImage;
}
