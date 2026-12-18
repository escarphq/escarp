// SPDX-License-Identifier: AGPL-3.0-only

import { createContext } from 'svelte';
import { setNodeField } from '#lib/features/documents/operations.ts';
import type { PublishedArticle } from '#lib/features/articles/api.ts';
import type { ArticleDocument, Breakpoint, NodeId } from '#lib/features/documents/types.ts';
import type { MediaResolver } from '#lib/features/reader/media.ts';
import { CommandRegistry, isApplePlatform } from '../core/commands.ts';
import { insertShape } from '../canvas/actions.ts';
import { BREAKPOINT_LABELS } from '../canvas/breakpoints.ts';
import { CanvasEditor } from '../canvas/canvas-editor.svelte.ts';
import { createCanvasCommands } from '../canvas/commands.ts';
import { CanvasInteraction } from '../canvas/interaction.svelte.ts';
import type { Point } from '../canvas/geometry.ts';
import type { TextEditor } from '../text/text-editor.svelte.ts';
import { createStudioCommands } from './studio-commands.ts';
import { findTool, type ToolId } from './tools.ts';
import { describePlainTitle, findTitleHeading, type PlainTitle } from './document-info.ts';

export { BREAKPOINT_LABELS };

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

function readStoredTheme(): StudioTheme {
	try {
		return localStorage.getItem(THEME_STORAGE_KEY) === 'light' ? 'light' : 'dark';
	} catch {
		return 'dark';
	}
}

export interface StudioSessionOptions {
	article: PublishedArticle;
	resolveMedia: MediaResolver;
}

export class StudioSession {
	readonly article: PublishedArticle;
	readonly editor: CanvasEditor;
	readonly interaction: CanvasInteraction;
	readonly commands: CommandRegistry;
	readonly resolveMedia: MediaResolver;
	readonly apple = isApplePlatform();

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
	openArticleOpen = $state(false);
	textNotice = $state<string | undefined>();
	#textEditor: TextEditor | undefined;

	constructor(options: StudioSessionOptions) {
		this.article = options.article;
		this.resolveMedia = options.resolveMedia;
		this.editor = new CanvasEditor(options.article.document);
		this.interaction = new CanvasInteraction(this.editor, () => this.guides);
		this.commands = new CommandRegistry(
			[...createCanvasCommands(this.editor), ...createStudioCommands(this)],
			this.apple
		);
	}

	get slug(): string {
		return this.article.slug;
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
		return this.editor.store.changed;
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
		if (this.editor.scoped && this.editor.layoutMode !== 'inherited') {
			return `This group arranges its elements on ${label}. Switch it to a free layout to position them.`;
		}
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

	startTextEdit(id: NodeId, point?: Point) {
		const { editor } = this;
		if (editor.readerPreview || !editor.can(id, 'editText')) return;
		this.finishTextEdit();
		this.setTool('select');
		editor.selection.replace([id]);
		this.textNotice = undefined;
		editor.textEdit = { id, point };
	}

	attachTextEditor(textEditor: TextEditor | undefined) {
		this.#textEditor = textEditor;
	}

	finishTextEdit() {
		const { editor } = this;
		const request = editor.textEdit;
		const textEditor = this.#textEditor;
		if (!request) return;
		editor.textEdit = undefined;
		this.#textEditor = undefined;
		const result = textEditor?.read();
		if (result?.kind === 'invalid') this.textNotice = result.reason;
		if (result?.kind !== 'changed' || !Object.hasOwn(this.document.nodes, request.id)) return;
		editor.store.commit({
			label: result.field === 'content' ? 'Edit heading' : 'Edit text',
			operations: [setNodeField(request.id, result.field, result.value)]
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
