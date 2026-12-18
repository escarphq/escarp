// SPDX-License-Identifier: AGPL-3.0-only

export interface PreviewParagraph {
	text: string;
	citations?: string[];
}

export interface PreviewSection {
	id: string;
	title: string;
	paragraphs: PreviewParagraph[];
}

export interface PreviewFact {
	label: string;
	value: string;
}

export interface PreviewReference {
	id: string;
	text: string;
	url?: string;
}

export interface PreviewRevision {
	number: number;
	revisedAt: string;
	author: string;
	summary: string;
}

export interface PreviewDocument {
	lead: PreviewParagraph[];
	sections: PreviewSection[];
	facts: PreviewFact[];
	references: PreviewReference[];
	revision: PreviewRevision;
}
