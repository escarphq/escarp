// SPDX-License-Identifier: AGPL-3.0-only

import BookOpenText from '@lucide/svelte/icons/book-open-text';
import Circle from '@lucide/svelte/icons/circle';
import ClipboardList from '@lucide/svelte/icons/clipboard-list';
import FileQuestionMark from '@lucide/svelte/icons/file-question-mark';
import Group from '@lucide/svelte/icons/group';
import Heading1 from '@lucide/svelte/icons/heading-1';
import Image from '@lucide/svelte/icons/image';
import Pilcrow from '@lucide/svelte/icons/pilcrow';
import Section from '@lucide/svelte/icons/section';
import Shapes from '@lucide/svelte/icons/shapes';
import Spline from '@lucide/svelte/icons/spline';
import Square from '@lucide/svelte/icons/square';
import UserRound from '@lucide/svelte/icons/user-round';
import { listKnownBlocks, toPlainText } from '#lib/features/documents/content.ts';
import { isShapeKind } from '#lib/features/documents/shapes.ts';
import { isKnownNode } from '#lib/features/documents/tree.ts';
import type { DocumentNode, KnownNode, KnownNodeType } from '#lib/features/documents/types.ts';

export type CanvasAction = 'select' | 'move' | 'resize' | 'rotate' | 'delete' | 'editText';
export type SimpleAction = 'editContent' | 'delete';

interface ModeActions {
	canvas: CanvasAction;
	simple: SimpleAction;
}

export type EditorMode = keyof ModeActions;

export type ElementCapabilities = {
	[Mode in EditorMode]: Readonly<Record<ModeActions[Mode], boolean>>;
};

export type ElementIcon = typeof Pilcrow;

export interface ElementDefinition<Node extends DocumentNode = DocumentNode> {
	label: string;
	icon: ElementIcon;
	placeable: boolean;
	capabilities: ElementCapabilities;
	describe: (node: Node) => string;
	iconFor?: (node: Node) => ElementIcon;
}

type ElementDefinitions = {
	[Type in KnownNodeType]: ElementDefinition<Extract<KnownNode, { type: Type }>>;
};

const EXCERPT_LENGTH = 48;

const FREELY_PLACED: ElementCapabilities['canvas'] = {
	select: true,
	move: true,
	resize: true,
	rotate: true,
	delete: true,
	editText: false
};

const STRUCTURAL: ElementCapabilities['canvas'] = {
	select: false,
	move: false,
	resize: false,
	rotate: false,
	delete: false,
	editText: false
};

const SHAPE_LABELS = { rectangle: 'Rectangle', ellipse: 'Ellipse' } as const;
const SHAPE_ICONS = { rectangle: Square, ellipse: Circle } as const;

function excerpt(text: string): string {
	const trimmed = text.trim();
	return trimmed.length > EXCERPT_LENGTH
		? `${trimmed.slice(0, EXCERPT_LENGTH).trimEnd()}…`
		: trimmed;
}

function describeTextBlocks(blocks: unknown): string {
	const [first] = listKnownBlocks(blocks);
	if (!first) return '';
	return excerpt(toPlainText(first.type === 'paragraph' ? first.content : first.items[0]));
}

const ELEMENTS: ElementDefinitions = {
	article: {
		label: 'Article',
		icon: BookOpenText,
		placeable: false,
		capabilities: { canvas: STRUCTURAL, simple: { editContent: false, delete: false } },
		describe: () => ''
	},
	profile: {
		label: 'Profile',
		icon: UserRound,
		placeable: false,
		capabilities: { canvas: STRUCTURAL, simple: { editContent: false, delete: false } },
		describe: () => ''
	},
	section: {
		label: 'Section',
		icon: Section,
		placeable: false,
		capabilities: { canvas: STRUCTURAL, simple: { editContent: false, delete: true } },
		describe: () => ''
	},
	group: {
		label: 'Group',
		icon: Group,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: false, delete: false } },
		describe: () => ''
	},
	heading: {
		label: 'Heading',
		icon: Heading1,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, delete: false, editText: true },
			simple: { editContent: true, delete: false }
		},
		describe: (node) => excerpt(toPlainText(node.content))
	},
	text: {
		label: 'Text',
		icon: Pilcrow,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: (node) => describeTextBlocks(node.blocks)
	},
	figure: {
		label: 'Figure',
		icon: Image,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: (node) => (typeof node.alt === 'string' ? excerpt(node.alt) : '')
	},
	facts: {
		label: 'Key facts',
		icon: ClipboardList,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: true, delete: true } },
		describe: () => ''
	},
	shape: {
		label: 'Shape',
		icon: Shapes,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: false, delete: false } },
		describe: (node) => (isShapeKind(node.shape) ? SHAPE_LABELS[node.shape] : ''),
		iconFor: (node) => (isShapeKind(node.shape) ? SHAPE_ICONS[node.shape] : Shapes)
	},
	path: {
		label: 'Drawing',
		icon: Spline,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: false, delete: false } },
		describe: (node) => (typeof node.alt === 'string' ? excerpt(node.alt) : '')
	}
};

const UNKNOWN_ELEMENT: ElementDefinition = {
	label: 'Unknown element',
	icon: FileQuestionMark,
	placeable: true,
	capabilities: { canvas: STRUCTURAL, simple: { editContent: false, delete: false } },
	describe: (node) => node.type
};

export function resolveElement(node: DocumentNode): ElementDefinition {
	if (!isKnownNode(node)) return UNKNOWN_ELEMENT;
	return ELEMENTS[node.type] as ElementDefinition;
}

export function resolveElementIcon(node: DocumentNode): ElementIcon {
	const definition = resolveElement(node);
	return definition.iconFor?.(node) ?? definition.icon;
}

export function canPerform<Mode extends EditorMode>(
	node: DocumentNode,
	mode: Mode,
	action: ModeActions[Mode]
): boolean {
	const capabilities: Readonly<Record<string, boolean>> = resolveElement(node).capabilities[mode];
	return capabilities[action];
}

export function isLocked(node: DocumentNode, mode: EditorMode): boolean {
	return !Object.values(resolveElement(node).capabilities[mode]).some(Boolean);
}

export function describeNode(node: DocumentNode): string {
	const definition = resolveElement(node);
	return definition.describe(node) || definition.label;
}
