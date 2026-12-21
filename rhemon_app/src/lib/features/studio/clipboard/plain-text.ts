// SPDX-License-Identifier: AGPL-3.0-only

import {
	listFactEntries,
	listKnownBlocks,
	toPlainText,
	type RenderableBlock
} from '#lib/features/documents/content.ts';
import { listElementContents } from '#lib/features/documents/element-contents.ts';
import type {
	ChartNode,
	DocumentNode,
	FormulaNode,
	NodeId,
	TableNode
} from '#lib/features/documents/types.ts';
import { listChildren, type ClipboardContent } from './clipboard-content.ts';

const PARAGRAPH_BREAK = '\n\n';

function joinLines(lines: readonly string[]): string {
	return lines.filter((line) => line !== '').join('\n');
}

function describeBlock(block: RenderableBlock): string {
	if (block.type === 'paragraph') return toPlainText(block.content);
	if (block.type === 'quote') {
		const attribution = toPlainText(block.attribution);
		return joinLines([toPlainText(block.content), attribution && `— ${attribution}`]);
	}
	return block.items
		.map((item, index) => `${block.ordered ? `${index + 1}.` : '•'} ${toPlainText(item)}`)
		.join('\n');
}

function toTable(rows: readonly (readonly string[])[]): string {
	return rows.map((cells) => cells.join('\t')).join('\n');
}

function describeTable({ rows }: TableNode): string {
	return toTable(rows.map(({ cells }) => cells.map(({ content }) => toPlainText(content))));
}

function describeChart({ title, categories, series }: ChartNode): string {
	const header = ['', ...series.map(({ name }) => name)];
	const rows = categories.map((category, index) => [
		category,
		...series.map(({ values }) => String(values[index] ?? ''))
	]);
	return joinLines([title, toTable([header, ...rows])]);
}

function describeOwnText(node: DocumentNode): string {
	switch (node.type) {
		case 'heading':
			return toPlainText(node.content);
		case 'text':
			return listKnownBlocks(node.blocks)
				.map(describeBlock)
				.filter((block) => block !== '')
				.join(PARAGRAPH_BREAK);
		case 'facts':
			return listFactEntries(node.entries)
				.map(({ label, value }) => `${toPlainText(label)}: ${toPlainText(value)}`)
				.join('\n');
		case 'table':
			return describeTable(node as TableNode);
		case 'chart':
			return describeChart(node as ChartNode);
		case 'formula':
			return (node as FormulaNode).tex;
		default:
			return typeof node.alt === 'string' ? node.alt : '';
	}
}

function describeCaption(node: DocumentNode): string {
	const caption = listElementContents(node).find(({ role }) => role === 'caption');
	return caption ? toPlainText(caption.content) : '';
}

export function describeAsPlainText({ roots, nodes }: ClipboardContent): string {
	const describe = (id: NodeId): string[] => [
		joinLines([describeOwnText(nodes[id]), describeCaption(nodes[id])]),
		...listChildren(nodes[id]).flatMap(describe)
	];
	return roots
		.flatMap(describe)
		.filter((text) => text !== '')
		.join(PARAGRAPH_BREAK);
}
