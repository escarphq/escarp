// SPDX-License-Identifier: AGPL-3.0-only

export interface ImageCredit {
	author: string;
	license: string;
	licenseUrl?: string;
	sourceUrl: string;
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

export interface SubjectGroup {
	subject: string;
	articles: ArticleSummary[];
}

export interface RecentChange {
	slug: string;
	title: string;
	subject: string;
	summary: string;
	changedAt: string;
}

export interface HomepageCollections {
	articleCount: number;
	subjects: SubjectGroup[];
	featured: ArticleSummary[];
	recentChanges: RecentChange[];
}
