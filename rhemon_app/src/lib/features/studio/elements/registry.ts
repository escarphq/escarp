// SPDX-License-Identifier: AGPL-3.0-only

import { m } from '#lib/paraglide/messages.js';
import BookOpenText from '@lucide/svelte/icons/book-open-text';
import ChartColumn from '@lucide/svelte/icons/chart-column';
import ClipboardList from '@lucide/svelte/icons/clipboard-list';
import FileQuestionMark from '@lucide/svelte/icons/file-question-mark';
import Group from '@lucide/svelte/icons/group';
import Heading1 from '@lucide/svelte/icons/heading-1';
import Image from '@lucide/svelte/icons/image';
import Pilcrow from '@lucide/svelte/icons/pilcrow';
import Section from '@lucide/svelte/icons/section';
import Sigma from '@lucide/svelte/icons/sigma';
import Shapes from '@lucide/svelte/icons/shapes';
import ShieldOff from '@lucide/svelte/icons/shield-off';
import Spline from '@lucide/svelte/icons/spline';
import Table from '@lucide/svelte/icons/table';
import Workflow from '@lucide/svelte/icons/workflow';
import UserRound from '@lucide/svelte/icons/user-round';
import {
	listBlockContents,
	listKnownBlocks,
	toPlainText
} from '#lib/features/documents/content.ts';
import { isShapeKind } from '#lib/features/documents/shapes.ts';
import { isKnownNode } from '#lib/features/documents/tree.ts';
import type {
	ArticleDocument,
	ConnectorNode,
	DocumentNode,
	KnownNode,
	KnownNodeType,
	NodeId
} from '#lib/features/documents/types.ts';
import { describeShape, resolveShapeIcon } from './shape-kinds.ts';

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
	describe: (node: Node, document?: ArticleDocument) => string;
	iconFor?: (node: Node) => ElementIcon;
}

type ElementDefinitions = {
	[Type in KnownNodeType]: ElementDefinition<Extract<KnownNode, { type: Type }>>;
};

const EXCERPT_LENGTH = 48;
const CONNECTED_EXCERPT_LENGTH = 16;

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

function excerpt(text: string, length = EXCERPT_LENGTH): string {
	const trimmed = text.trim();
	return trimmed.length > length ? `${trimmed.slice(0, length).trimEnd()}…` : trimmed;
}

function describeTextBlocks(blocks: unknown): string {
	const [first] = listKnownBlocks(blocks);
	if (!first) return '';
	return excerpt(toPlainText(listBlockContents(first)[0]));
}

function describeConnector(node: ConnectorNode, document: ArticleDocument): string {
	const describeEnd = (id: NodeId | undefined) => {
		const end = id !== undefined && Object.hasOwn(document.nodes, id) ? document.nodes[id] : null;
		return end ? excerpt(describeNode(end), CONNECTED_EXCERPT_LENGTH) : UNKNOWN_ELEMENT.label;
	};
	return `${describeEnd(node.from?.node)} → ${describeEnd(node.to?.node)}`;
}

const ELEMENTS: ElementDefinitions = {
	article: {
		get label() {
			return m.studio_element_article();
		},
		icon: BookOpenText,
		placeable: false,
		capabilities: { canvas: STRUCTURAL, simple: { editContent: false, delete: false } },
		describe: () => ''
	},
	profile: {
		get label() {
			return m.studio_element_profile();
		},
		icon: UserRound,
		placeable: false,
		capabilities: { canvas: STRUCTURAL, simple: { editContent: false, delete: false } },
		describe: () => ''
	},
	section: {
		get label() {
			return m.studio_element_section();
		},
		icon: Section,
		placeable: false,
		capabilities: { canvas: STRUCTURAL, simple: { editContent: false, delete: true } },
		describe: () => ''
	},
	group: {
		get label() {
			return m.studio_element_group();
		},
		icon: Group,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: false, delete: false } },
		describe: () => ''
	},
	heading: {
		get label() {
			return m.studio_element_heading();
		},
		icon: Heading1,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, delete: false, editText: true },
			simple: { editContent: true, delete: false }
		},
		describe: (node) => excerpt(toPlainText(node.content))
	},
	text: {
		get label() {
			return m.studio_element_text();
		},
		icon: Pilcrow,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: (node) => describeTextBlocks(node.blocks)
	},
	figure: {
		get label() {
			return m.studio_element_figure();
		},
		icon: Image,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: (node) => (typeof node.alt === 'string' ? excerpt(node.alt) : '')
	},
	facts: {
		get label() {
			return m.studio_element_facts();
		},
		icon: ClipboardList,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: () => ''
	},
	shape: {
		get label() {
			return m.studio_element_shape();
		},
		icon: Shapes,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: false, delete: false } },
		describe: (node) => (isShapeKind(node.shape) ? describeShape(node.shape) : ''),
		iconFor: (node) => (isShapeKind(node.shape) ? resolveShapeIcon(node.shape) : Shapes)
	},
	path: {
		get label() {
			return m.studio_element_drawing();
		},
		icon: Spline,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: false, delete: false } },
		describe: (node) => (typeof node.alt === 'string' ? excerpt(node.alt) : '')
	},
	table: {
		get label() {
			return m.studio_element_table();
		},
		icon: Table,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: (node) => excerpt(toPlainText(node.caption))
	},
	chart: {
		get label() {
			return m.studio_element_chart();
		},
		icon: ChartColumn,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: (node) => (typeof node.title === 'string' ? excerpt(node.title) : '')
	},
	formula: {
		get label() {
			return m.studio_element_formula();
		},
		icon: Sigma,
		placeable: true,
		capabilities: {
			canvas: { ...FREELY_PLACED, editText: true },
			simple: { editContent: true, delete: true }
		},
		describe: (node) => (typeof node.tex === 'string' ? excerpt(node.tex) : '')
	},
	connector: {
		get label() {
			return m.studio_element_connector();
		},
		icon: Workflow,
		placeable: false,
		capabilities: {
			canvas: { ...STRUCTURAL, select: true, delete: true },
			simple: { editContent: false, delete: false }
		},
		describe: (node, document) => (document ? describeConnector(node, document) : '')
	},
	redacted: {
		get label() {
			return m.studio_element_redacted();
		},
		icon: ShieldOff,
		placeable: true,
		capabilities: { canvas: FREELY_PLACED, simple: { editContent: false, delete: true } },
		describe: () => ''
	}
};

const UNKNOWN_ELEMENT: ElementDefinition = {
	get label() {
		return m.studio_element_unknown();
	},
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

export function isUneditable(node: DocumentNode, mode: EditorMode): boolean {
	return !Object.values(resolveElement(node).capabilities[mode]).some(Boolean);
}

export function describeNode(node: DocumentNode, document?: ArticleDocument): string {
	const definition = resolveElement(node);
	return definition.describe(node, document) || definition.label;
}
