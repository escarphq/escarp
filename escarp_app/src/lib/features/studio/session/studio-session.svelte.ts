// SPDX-License-Identifier: AGPL-3.0-only

import { createContext } from 'svelte';
import { setNodeField } from '#lib/features/documents/operations.ts';
import type { ArticleDocument, Breakpoint, NodeId } from '#lib/features/documents/types.ts';
import type { MediaResolver } from '#lib/features/reader/media.ts';
import { CommandRegistry, isApplePlatform } from '../core/commands.ts';
import { insertShape } from '../canvas/actions.ts';
import { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { createCanvasCommands } from '../canvas/commands.ts';
import { CanvasInteraction } from '../canvas/interaction.svelte.ts';
import { createStudioCommands } from './studio-commands.ts';
import { findTool, type ToolId } from './tools.ts';
import {
	describePlainTitle,
	findTitleHeading,
	type PlainTitle,
	type StudioDocumentInfo
} from './document-info.ts';

export type StudioTheme = 'dark' | 'light';
export type LeftPanelTab = 'layers' | 'insert' | 'assets';
export type InspectorTab = 'design' | 'content' | 'document';
export type ArtboardTheme = 'light' | 'dark';

export interface PanelLayout {
	leftOpen: boolean;
	leftWidth: number;
	leftTab: LeftPanelTab;
	inspectorOpen: boolean;
	inspectorWidth: number;
	inspectorTab: InspectorTab;
}

export interface ViewOptions {
	rulers: boolean;
	dotGrid: boolean;
	artboardTheme: ArtboardTheme;
}

export interface Guide {
	id: number;
	axis: 'x' | 'y';
	position: number;
}

export interface ContextMenuRequest {
	x: number;
	y: number;
	targetId: NodeId | undefined;
}

export const PANEL_WIDTH_LIMITS = {
	left: { min: 208, max: 440, initial: 264 },
	inspector: { min: 240, max: 420, initial: 288 }
} as const;

const THEME_STORAGE_KEY = 'escarp-studio-theme';

export const BREAKPOINT_LABELS: Readonly<Record<Breakpoint, string>> = {
	wide: 'Desktop',
	medium: 'Tablet',
	compact: 'Mobile'
};

function readStoredTheme(): StudioTheme {
	try {
		return localStorage.getItem(THEME_STORAGE_KEY) === 'light' ? 'light' : 'dark';
	} catch {
		return 'dark';
	}
}

export interface StudioSessionOptions {
	slug: string;
	document: ArticleDocument;
	resolveMedia: MediaResolver;
	availableDocuments: readonly StudioDocumentInfo[];
}

export class StudioSession {
	readonly slug: string;
	readonly editor: CanvasEditor;
	readonly interaction: CanvasInteraction;
	readonly commands: CommandRegistry;
	readonly resolveMedia: MediaResolver;
	readonly availableDocuments: readonly StudioDocumentInfo[];
	readonly apple = isApplePlatform();
	readonly #initialDocument: ArticleDocument;

	tool = $state<ToolId>('select');
	theme = $state<StudioTheme>('dark');
	panels = $state<PanelLayout>({
		leftOpen: true,
		leftWidth: PANEL_WIDTH_LIMITS.left.initial,
		leftTab: 'layers',
		inspectorOpen: true,
		inspectorWidth: PANEL_WIDTH_LIMITS.inspector.initial,
		inspectorTab: 'design'
	});
	view = $state<ViewOptions>({ rulers: true, dotGrid: true, artboardTheme: 'light' });
	guides = $state.raw<readonly Guide[]>([]);
	contextMenu = $state.raw<ContextMenuRequest | undefined>();
	shortcutsOpen = $state(false);

	constructor(options: StudioSessionOptions) {
		this.slug = options.slug;
		this.resolveMedia = options.resolveMedia;
		this.availableDocuments = options.availableDocuments;
		this.#initialDocument = options.document;
		this.editor = new CanvasEditor(options.document);
		this.interaction = new CanvasInteraction(this.editor);
		this.commands = new CommandRegistry(
			[...createCanvasCommands(this.editor), ...createStudioCommands(this)],
			this.apple
		);
	}

	get document(): ArticleDocument {
		return this.editor.document;
	}

	get titleHeadingId(): NodeId | undefined {
		return findTitleHeading(this.document, this.editor.tree);
	}

	get title(): PlainTitle {
		return describePlainTitle(this.document, this.titleHeadingId);
	}

	get dirty(): boolean {
		return this.editor.store.committedDocument !== this.#initialDocument;
	}

	restoreTheme() {
		this.theme = readStoredTheme();
	}

	setTheme(theme: StudioTheme) {
		this.theme = theme;
		try {
			localStorage.setItem(THEME_STORAGE_KEY, theme);
		} catch (error) {
			console.warn('The Studio theme could not be stored.', error);
		}
	}

	toolUnavailableReason(id: ToolId): string | undefined {
		const tool = findTool(id);
		if (tool.unavailableReason) return tool.unavailableReason;
		if (tool.shape && !this.editor.editable) return this.freeLayoutReason();
		return undefined;
	}

	freeLayoutReason(): string {
		const label = BREAKPOINT_LABELS[this.editor.breakpoint];
		return this.editor.layoutMode === 'inherited'
			? `${label} inherits the Desktop layout. Edit positions on Desktop.`
			: `${label} uses the reading flow. Free positioning needs a free layout.`;
	}

	setTool(id: ToolId) {
		if (this.toolUnavailableReason(id)) return;
		const tool = findTool(id);
		this.tool = id;
		this.interaction.panTool = id === 'hand';
		const shape = tool.shape;
		this.interaction.placer = shape
			? (point) => {
					insertShape(this.editor, shape, point);
					this.setTool('select');
				}
			: undefined;
	}

	setBreakpoint(breakpoint: Breakpoint) {
		this.editor.breakpoint = breakpoint;
		if (this.toolUnavailableReason(this.tool)) this.setTool('select');
	}

	renameTitle(text: string) {
		const id = this.titleHeadingId;
		const title = text.trim();
		if (id === undefined || title === '' || !this.title.editable || title === this.title.text) {
			return;
		}
		this.editor.store.commit({
			label: 'Rename document',
			operations: [setNodeField(id, 'content', [{ type: 'text', text: title }])]
		});
	}

	openContextMenu(request: ContextMenuRequest) {
		this.contextMenu = request;
	}

	closeContextMenu() {
		this.contextMenu = undefined;
	}
}

export const [getStudioSession, setStudioSession] = createContext<StudioSession>();
