// SPDX-License-Identifier: AGPL-3.0-only

export interface ContentsEntry {
	id: string;
	title: string;
	language?: string;
	subentries?: ContentsEntry[];
}

export interface LeveledEntry extends ContentsEntry {
	level: number;
}

export function nestContents(entries: readonly LeveledEntry[]): ContentsEntry[] {
	const mainLevel = Math.min(...entries.map(({ level }) => level));
	const nested: ContentsEntry[] = [];
	for (const { level, ...entry } of entries) {
		const parent = nested.at(-1);
		if (level > mainLevel && parent) (parent.subentries ??= []).push(entry);
		else nested.push(entry);
	}
	return nested;
}
